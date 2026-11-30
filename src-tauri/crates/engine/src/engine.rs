use std::collections::VecDeque;

use crate::board::{
    nearest_transit, nearest_utility, ColorGroup, SpaceKind, BOARD, BOARD_SIZE, GO_SPACE,
    JAIL_SPACE, TRANSIT_SPACES, UTILITY_SPACES,
};
use crate::cards::{CardEffect, DeckKind, DeckState, NearestKind};
use crate::rng::Rng;
use crate::types::{
    AuctionState, BankSupply, Creditor, DebtState, GameAction, GameError, GameEvent, PlayerConfig,
    PlayerId, PlayerState, PropertyState, ResumePhase, SeatKind, TradeOffer, TradeReturnPhase,
    TurnPhase, GO_SALARY, JAIL_BAIL, PLAYER_COUNT, STARTING_CASH,
};

/// Complete deterministic state of a 4-player single-player-vs-AI match.
#[derive(Debug, Clone)]
pub struct GameState {
    pub turn_number: u32,
    pub current_player: PlayerId,
    pub players: Vec<PlayerState>,
    pub properties: [PropertyState; BOARD_SIZE],
    pub bank: BankSupply,
    pub chance_deck: DeckState,
    pub community_chest_deck: DeckState,
    pub phase: TurnPhase,
    pub last_roll: Option<(u8, u8)>,
    pub pending_debts: VecDeque<DebtState>,
    pub pending_auctions: VecDeque<usize>,
    pub trades_attempted_this_turn: u8,
    pub rng: Rng,
}

impl GameState {
    /// Initializes a new 4-player match (`1` Human + `3` AI) with shuffled card decks.
    pub fn new(seed: u64, configs: Vec<PlayerConfig>) -> Result<Self, GameError> {
        if configs.len() != PLAYER_COUNT {
            return Err(GameError::InvalidPlayerCount);
        }

        let human_count = configs
            .iter()
            .filter(|c| matches!(c.seat, SeatKind::Human))
            .count();
        if human_count != 1 {
            return Err(GameError::InvalidSeatLayout);
        }

        Ok(Self::build_unchecked(seed, configs))
    }

    /// Initializes a 4-player match with arbitrary seat assignments (for headless AI simulations).
    #[cfg(test)]
    pub(crate) fn new_for_simulation(seed: u64, configs: Vec<PlayerConfig>) -> Self {
        assert_eq!(configs.len(), PLAYER_COUNT);
        Self::build_unchecked(seed, configs)
    }

    fn build_unchecked(seed: u64, configs: Vec<PlayerConfig>) -> Self {
        let mut rng = Rng::new(seed);
        let chance_deck = DeckState::new_shuffled(DeckKind::Chance, &mut rng);
        let community_chest_deck = DeckState::new_shuffled(DeckKind::CommunityChest, &mut rng);

        let players = configs
            .into_iter()
            .enumerate()
            .map(|(idx, cfg)| PlayerState {
                id: PlayerId(idx),
                name: cfg.name,
                seat: cfg.seat,
                cash: STARTING_CASH,
                position: GO_SPACE,
                in_jail: false,
                jail_turns: 0,
                consecutive_doubles: 0,
                jail_cards: Vec::new(),
                bankrupt: false,
            })
            .collect();

        Self {
            turn_number: 1,
            current_player: PlayerId(0),
            players,
            properties: [PropertyState::default(); BOARD_SIZE],
            bank: BankSupply::default(),
            chance_deck,
            community_chest_deck,
            phase: TurnPhase::AwaitingRoll,
            last_roll: None,
            pending_debts: VecDeque::new(),
            pending_auctions: VecDeque::new(),
            trades_attempted_this_turn: 0,
            rng,
        }
    }

    /// Returns which player is expected to act in the current turn phase, or `None` if game over.
    pub fn active_decision_maker(&self) -> Option<PlayerId> {
        match &self.phase {
            TurnPhase::AwaitingRoll
            | TurnPhase::AwaitingBuyOrAuction { .. }
            | TurnPhase::TurnComplete => Some(self.current_player),
            TurnPhase::Auction(a) => Some(a.current_bidder),
            TurnPhase::AwaitingDebtResolution(d) => Some(d.debtor),
            TurnPhase::AwaitingTradeResponse { offer, .. } => Some(offer.to),
            TurnPhase::GameOver { .. } => None,
        }
    }

    /// Returns an immutable reference to a player by ID.
    pub fn player(&self, id: PlayerId) -> &PlayerState {
        &self.players[id.0]
    }

    /// Counts non-bankrupt players still in the match.
    pub fn active_player_count(&self) -> usize {
        self.players.iter().filter(|p| !p.bankrupt).count()
    }

    /// Checks whether `owner` holds every space in `group`.
    pub fn owns_full_group(&self, owner: PlayerId, group: ColorGroup) -> bool {
        group
            .members()
            .iter()
            .all(|&idx| self.properties[idx].owner == Some(owner))
    }

    /// Counts how many unmortgaged transit stations `owner` holds.
    pub fn owned_unmortgaged_transits(&self, owner: PlayerId) -> usize {
        TRANSIT_SPACES
            .iter()
            .filter(|&&idx| {
                let prop = self.properties[idx];
                prop.owner == Some(owner) && !prop.mortgaged
            })
            .count()
    }

    /// Counts how many unmortgaged utilities `owner` holds.
    pub fn owned_unmortgaged_utilities(&self, owner: PlayerId) -> usize {
        UTILITY_SPACES
            .iter()
            .filter(|&&idx| {
                let prop = self.properties[idx];
                prop.owner == Some(owner) && !prop.mortgaged
            })
            .count()
    }

    /// Computes rent owed by `payer` when landing on `space_idx`.
    /// Returns `None` if unowned, self-owned, or mortgaged.
    pub fn calculate_rent(
        &self,
        space_idx: usize,
        payer: PlayerId,
        dice_total: u8,
        transit_multiplier: u32,
        utility_override_multiplier: Option<u32>,
    ) -> Option<(PlayerId, u32)> {
        let prop = self.properties[space_idx];
        let owner = prop.owner?;
        if owner == payer || prop.mortgaged {
            return None;
        }

        let amount = match BOARD[space_idx].kind {
            SpaceKind::Street(street) => {
                if prop.buildings == 0 {
                    let base = street.rents[0];
                    if self.owns_full_group(owner, street.group) {
                        base * 2
                    } else {
                        base
                    }
                } else {
                    street.rents[prop.buildings as usize]
                }
            }
            SpaceKind::Transit { .. } => {
                let count = self.owned_unmortgaged_transits(owner);
                if count == 0 {
                    0
                } else {
                    25 * (1 << (count - 1)) * transit_multiplier
                }
            }
            SpaceKind::Utility { .. } => {
                let count = self.owned_unmortgaged_utilities(owner);
                let mult = utility_override_multiplier.unwrap_or(if count >= 2 { 10 } else { 4 });
                dice_total as u32 * mult
            }
            _ => return None,
        };

        Some((owner, amount))
    }

    /// Computes total cash `player_id` can raise by selling all buildings (at 50%) and mortgaging all unmortgaged properties.
    pub fn max_recoverable_cash(&self, player_id: PlayerId) -> u32 {
        let mut total = self.players[player_id.0].cash;
        for (idx, prop) in self.properties.iter().enumerate() {
            if prop.owner != Some(player_id) {
                continue;
            }
            if let Some(street) = BOARD[idx].as_street() {
                total += prop.buildings as u32 * (street.group.house_cost() / 2);
            }
            if !prop.mortgaged {
                if let Some(m) = BOARD[idx].mortgage_value() {
                    total += m;
                }
            }
        }
        total
    }

    /// Applies one game action and returns the resulting ordered events.
    pub fn apply_action(&mut self, action: GameAction) -> Result<Vec<GameEvent>, GameError> {
        if matches!(self.phase, TurnPhase::GameOver { .. }) {
            return Err(GameError::GameAlreadyOver);
        }

        let mut events = Vec::new();
        match action {
            GameAction::RollDice => self.handle_roll(&mut events)?,
            GameAction::PayJailBail => self.handle_pay_jail_bail(&mut events)?,
            GameAction::UseJailCard => self.handle_use_jail_card(&mut events)?,
            GameAction::BuyProperty => self.handle_buy_property(&mut events)?,
            GameAction::DeclineProperty => self.handle_decline_property(&mut events)?,
            GameAction::PlaceBid { bidder, amount } => {
                self.handle_place_bid(bidder, amount, &mut events)?
            }
            GameAction::PassAuction { bidder } => self.handle_pass_auction(bidder, &mut events)?,
            GameAction::BuildHouse { space_idx } => {
                self.handle_build_house(space_idx, &mut events)?
            }
            GameAction::SellBuilding { space_idx } => {
                self.handle_sell_building(space_idx, &mut events)?
            }
            GameAction::LiquidateGroupBuildings { group } => {
                self.handle_liquidate_group_buildings(group, &mut events)?
            }
            GameAction::MortgageProperty { space_idx } => {
                self.handle_mortgage_property(space_idx, &mut events)?
            }
            GameAction::UnmortgageProperty { space_idx } => {
                self.handle_unmortgage_property(space_idx, &mut events)?
            }
            GameAction::ProposeTrade(offer) => self.handle_propose_trade(offer)?,
            GameAction::AcceptTrade => self.handle_accept_trade(&mut events)?,
            GameAction::RejectTrade => self.handle_reject_trade(&mut events)?,
            GameAction::PayDebt => self.handle_pay_debt(&mut events)?,
            GameAction::DeclareBankruptcy => self.handle_declare_bankruptcy(&mut events)?,
            GameAction::EndTurn => self.handle_end_turn()?,
        }

        Ok(events)
    }

    /// Deterministic roll entry point for unit tests.
    #[cfg(test)]
    pub(crate) fn apply_forced_roll(
        &mut self,
        d1: u8,
        d2: u8,
    ) -> Result<Vec<GameEvent>, GameError> {
        if matches!(self.phase, TurnPhase::GameOver { .. }) {
            return Err(GameError::GameAlreadyOver);
        }
        if self.phase != TurnPhase::AwaitingRoll {
            return Err(GameError::InvalidPhase);
        }
        let mut events = Vec::new();
        self.resolve_dice_roll(d1, d2, &mut events);
        Ok(events)
    }

    fn handle_roll(&mut self, events: &mut Vec<GameEvent>) -> Result<(), GameError> {
        if self.phase != TurnPhase::AwaitingRoll {
            return Err(GameError::InvalidPhase);
        }
        let (d1, d2) = self.rng.roll_2d6();
        self.resolve_dice_roll(d1, d2, events);
        Ok(())
    }

    fn resolve_dice_roll(&mut self, d1: u8, d2: u8, events: &mut Vec<GameEvent>) {
        let pid = self.current_player;
        self.last_roll = Some((d1, d2));
        events.push(GameEvent::DiceRolled {
            player: pid,
            die1: d1,
            die2: d2,
        });

        let is_doubles = d1 == d2;
        let steps = (d1 + d2) as usize;

        if self.players[pid.0].in_jail {
            if is_doubles {
                self.players[pid.0].in_jail = false;
                self.players[pid.0].jail_turns = 0;
                self.players[pid.0].consecutive_doubles = 0;
                events.push(GameEvent::ExitedJail {
                    player: pid,
                    reason: "doubles",
                });
                self.move_player_by_steps(pid, steps, true, events);
                let landed = self.players[pid.0].position;
                self.resolve_landing(pid, landed, d1 + d2, 1, None, events);
            } else {
                self.players[pid.0].jail_turns += 1;
                if self.players[pid.0].jail_turns >= 3 {
                    self.players[pid.0].in_jail = false;
                    self.players[pid.0].jail_turns = 0;
                    self.players[pid.0].consecutive_doubles = 0;
                    events.push(GameEvent::ExitedJail {
                        player: pid,
                        reason: "forced_bail",
                    });

                    if self.players[pid.0].cash >= JAIL_BAIL {
                        self.players[pid.0].cash -= JAIL_BAIL;
                        events.push(GameEvent::TaxPaid {
                            player: pid,
                            amount: JAIL_BAIL,
                        });
                        self.move_player_by_steps(pid, steps, true, events);
                        let landed = self.players[pid.0].position;
                        self.resolve_landing(pid, landed, d1 + d2, 1, None, events);
                    } else {
                        self.phase = TurnPhase::AwaitingDebtResolution(DebtState {
                            debtor: pid,
                            creditor: Creditor::Bank,
                            amount_owed: JAIL_BAIL,
                            resume: ResumePhase::MoveAfterForcedBail { steps: d1 + d2 },
                        });
                        events.push(GameEvent::DebtRaised {
                            debtor: pid,
                            creditor: Creditor::Bank,
                            amount: JAIL_BAIL,
                        });
                    }
                } else {
                    self.phase = TurnPhase::TurnComplete;
                }
            }
            return;
        }

        if is_doubles {
            self.players[pid.0].consecutive_doubles += 1;
            if self.players[pid.0].consecutive_doubles >= 3 {
                self.send_to_jail(pid, events);
                self.phase = TurnPhase::TurnComplete;
                return;
            }
        } else {
            self.players[pid.0].consecutive_doubles = 0;
        }

        self.move_player_by_steps(pid, steps, true, events);
        let landed = self.players[pid.0].position;
        self.resolve_landing(pid, landed, d1 + d2, 1, None, events);
    }

    fn handle_pay_jail_bail(&mut self, events: &mut Vec<GameEvent>) -> Result<(), GameError> {
        if self.phase != TurnPhase::AwaitingRoll {
            return Err(GameError::InvalidPhase);
        }
        let pid = self.current_player;
        if !self.players[pid.0].in_jail {
            return Err(GameError::NotInJail);
        }
        if self.players[pid.0].cash < JAIL_BAIL {
            return Err(GameError::InsufficientFunds);
        }
        self.players[pid.0].cash -= JAIL_BAIL;
        self.players[pid.0].in_jail = false;
        self.players[pid.0].jail_turns = 0;
        events.push(GameEvent::TaxPaid {
            player: pid,
            amount: JAIL_BAIL,
        });
        events.push(GameEvent::ExitedJail {
            player: pid,
            reason: "paid_bail",
        });
        Ok(())
    }

    fn handle_use_jail_card(&mut self, events: &mut Vec<GameEvent>) -> Result<(), GameError> {
        if self.phase != TurnPhase::AwaitingRoll {
            return Err(GameError::InvalidPhase);
        }
        let pid = self.current_player;
        if !self.players[pid.0].in_jail {
            return Err(GameError::NotInJail);
        }
        let deck_kind = self.players[pid.0]
            .jail_cards
            .pop()
            .ok_or(GameError::NoJailCard)?;
        match deck_kind {
            DeckKind::Chance => self.chance_deck.return_jail_card(),
            DeckKind::CommunityChest => self.community_chest_deck.return_jail_card(),
        }
        self.players[pid.0].in_jail = false;
        self.players[pid.0].jail_turns = 0;
        events.push(GameEvent::ExitedJail {
            player: pid,
            reason: "jail_card",
        });
        Ok(())
    }

    fn move_player_by_steps(
        &mut self,
        pid: PlayerId,
        steps: usize,
        collect_go: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let from = self.players[pid.0].position;
        let raw = from + steps;
        let to = raw % BOARD_SIZE;
        if collect_go && raw >= BOARD_SIZE {
            self.players[pid.0].cash += GO_SALARY;
            events.push(GameEvent::PassedGo {
                player: pid,
                amount: GO_SALARY,
            });
        }
        self.players[pid.0].position = to;
        events.push(GameEvent::PlayerMoved {
            player: pid,
            from,
            to,
        });
    }

    fn move_player_to(
        &mut self,
        pid: PlayerId,
        target: usize,
        collect_go: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let from = self.players[pid.0].position;
        if collect_go && target <= from {
            self.players[pid.0].cash += GO_SALARY;
            events.push(GameEvent::PassedGo {
                player: pid,
                amount: GO_SALARY,
            });
        }
        self.players[pid.0].position = target;
        events.push(GameEvent::PlayerMoved {
            player: pid,
            from,
            to: target,
        });
    }

    fn send_to_jail(&mut self, pid: PlayerId, events: &mut Vec<GameEvent>) {
        let from = self.players[pid.0].position;
        self.players[pid.0].position = JAIL_SPACE;
        self.players[pid.0].in_jail = true;
        self.players[pid.0].jail_turns = 0;
        self.players[pid.0].consecutive_doubles = 0;
        events.push(GameEvent::PlayerMoved {
            player: pid,
            from,
            to: JAIL_SPACE,
        });
        events.push(GameEvent::SentToJail { player: pid });
    }

    fn resolve_landing(
        &mut self,
        pid: PlayerId,
        space_idx: usize,
        dice_total: u8,
        transit_multiplier: u32,
        utility_override_multiplier: Option<u32>,
        events: &mut Vec<GameEvent>,
    ) {
        match BOARD[space_idx].kind {
            SpaceKind::Go | SpaceKind::Jail | SpaceKind::FreeParking => {
                self.finish_landing_or_continue(events);
            }
            SpaceKind::GoToJail => {
                self.send_to_jail(pid, events);
                self.phase = TurnPhase::TurnComplete;
            }
            SpaceKind::Tax { amount } => {
                self.charge_player(
                    pid,
                    Creditor::Bank,
                    amount,
                    ResumePhase::AfterLanding,
                    events,
                );
                self.advance_pending_or_finish(events);
            }
            SpaceKind::CardDraw(deck_kind) => {
                let card = match deck_kind {
                    DeckKind::Chance => self.chance_deck.draw(),
                    DeckKind::CommunityChest => self.community_chest_deck.draw(),
                };
                events.push(GameEvent::CardDrawn {
                    player: pid,
                    deck: deck_kind,
                    card_id: card.id,
                    description: card.description,
                });
                self.apply_card_effect(pid, deck_kind, card.effect, dice_total, events);
            }
            SpaceKind::Street(_) | SpaceKind::Transit { .. } | SpaceKind::Utility { .. } => {
                match self.properties[space_idx].owner {
                    None => {
                        self.phase = TurnPhase::AwaitingBuyOrAuction { space_idx };
                    }
                    Some(owner) if owner == pid => {
                        self.finish_landing_or_continue(events);
                    }
                    Some(_) => {
                        if let Some((creditor, rent)) = self.calculate_rent(
                            space_idx,
                            pid,
                            dice_total,
                            transit_multiplier,
                            utility_override_multiplier,
                        ) {
                            if rent > 0 {
                                self.charge_player(
                                    pid,
                                    Creditor::Player(creditor),
                                    rent,
                                    ResumePhase::AfterLanding,
                                    events,
                                );
                            }
                        }
                        self.advance_pending_or_finish(events);
                    }
                }
            }
        }
    }

    fn apply_card_effect(
        &mut self,
        pid: PlayerId,
        deck_kind: DeckKind,
        effect: CardEffect,
        dice_total: u8,
        events: &mut Vec<GameEvent>,
    ) {
        match effect {
            CardEffect::AdvanceTo { target, collect_go } => {
                self.move_player_to(pid, target, collect_go, events);
                self.resolve_landing(pid, target, dice_total, 1, None, events);
            }
            CardEffect::AdvanceToNearest(kind) => {
                let from = self.players[pid.0].position;
                let target = match kind {
                    NearestKind::Transit => nearest_transit(from),
                    NearestKind::Utility => nearest_utility(from),
                };
                self.move_player_to(pid, target, true, events);
                match kind {
                    NearestKind::Transit => {
                        self.resolve_landing(pid, target, dice_total, 2, None, events);
                    }
                    NearestKind::Utility => {
                        let (u1, u2) = self.rng.roll_2d6();
                        let fresh_total = u1 + u2;
                        if self.properties[target].owner.is_some()
                            && self.properties[target].owner != Some(pid)
                            && !self.properties[target].mortgaged
                        {
                            events.push(GameEvent::DiceRolled {
                                player: pid,
                                die1: u1,
                                die2: u2,
                            });
                        }
                        self.resolve_landing(pid, target, fresh_total, 1, Some(10), events);
                    }
                }
            }
            CardEffect::MoveBack(steps) => {
                let from = self.players[pid.0].position;
                let to = (from + BOARD_SIZE - (steps % BOARD_SIZE)) % BOARD_SIZE;
                self.players[pid.0].position = to;
                events.push(GameEvent::PlayerMoved {
                    player: pid,
                    from,
                    to,
                });
                self.resolve_landing(pid, to, dice_total, 1, None, events);
            }
            CardEffect::GoToJail => {
                self.send_to_jail(pid, events);
                self.phase = TurnPhase::TurnComplete;
            }
            CardEffect::GetOutOfJailFree => {
                self.players[pid.0].jail_cards.push(deck_kind);
                self.finish_landing_or_continue(events);
            }
            CardEffect::CashFromBank(amount) => {
                self.players[pid.0].cash += amount;
                self.finish_landing_or_continue(events);
            }
            CardEffect::CashToBank(amount) => {
                self.charge_player(
                    pid,
                    Creditor::Bank,
                    amount,
                    ResumePhase::AfterLanding,
                    events,
                );
                self.advance_pending_or_finish(events);
            }
            CardEffect::Repairs {
                per_house,
                per_hotel,
            } => {
                let mut total = 0;
                for prop in &self.properties {
                    if prop.owner == Some(pid) && prop.buildings > 0 {
                        if prop.buildings == 5 {
                            total += per_hotel;
                        } else {
                            total += prop.buildings as u32 * per_house;
                        }
                    }
                }
                if total > 0 {
                    self.charge_player(
                        pid,
                        Creditor::Bank,
                        total,
                        ResumePhase::AfterLanding,
                        events,
                    );
                }
                self.advance_pending_or_finish(events);
            }
            CardEffect::CollectFromEachPlayer(amount) => {
                let opponents: Vec<PlayerId> = self
                    .players
                    .iter()
                    .filter(|p| !p.bankrupt && p.id != pid)
                    .map(|p| p.id)
                    .collect();
                for opp in opponents {
                    self.charge_player(
                        opp,
                        Creditor::Player(pid),
                        amount,
                        ResumePhase::AfterLanding,
                        events,
                    );
                }
                self.advance_pending_or_finish(events);
            }
            CardEffect::PayEachPlayer(amount) => {
                let opponents: Vec<PlayerId> = self
                    .players
                    .iter()
                    .filter(|p| !p.bankrupt && p.id != pid)
                    .map(|p| p.id)
                    .collect();
                for opp in opponents {
                    self.charge_player(
                        pid,
                        Creditor::Player(opp),
                        amount,
                        ResumePhase::AfterLanding,
                        events,
                    );
                }
                self.advance_pending_or_finish(events);
            }
        }
    }

    fn charge_player(
        &mut self,
        debtor: PlayerId,
        creditor: Creditor,
        amount: u32,
        resume: ResumePhase,
        events: &mut Vec<GameEvent>,
    ) {
        if self.players[debtor.0].cash >= amount {
            self.players[debtor.0].cash -= amount;
            match creditor {
                Creditor::Bank => {
                    events.push(GameEvent::TaxPaid {
                        player: debtor,
                        amount,
                    });
                }
                Creditor::Player(to) => {
                    self.players[to.0].cash += amount;
                    events.push(GameEvent::RentPaid {
                        from: debtor,
                        to,
                        space_idx: self.players[debtor.0].position,
                        amount,
                    });
                }
            }
        } else {
            self.pending_debts.push_back(DebtState {
                debtor,
                creditor,
                amount_owed: amount,
                resume,
            });
            events.push(GameEvent::DebtRaised {
                debtor,
                creditor,
                amount,
            });
        }
    }

    fn handle_buy_property(&mut self, events: &mut Vec<GameEvent>) -> Result<(), GameError> {
        let space_idx = match self.phase {
            TurnPhase::AwaitingBuyOrAuction { space_idx } => space_idx,
            _ => return Err(GameError::InvalidPhase),
        };
        let pid = self.current_player;
        let price = BOARD[space_idx]
            .purchase_price()
            .ok_or(GameError::NotPurchasable)?;
        if self.properties[space_idx].owner.is_some() {
            return Err(GameError::AlreadyOwned);
        }
        if self.players[pid.0].cash < price {
            return Err(GameError::InsufficientFunds);
        }

        self.players[pid.0].cash -= price;
        self.properties[space_idx].owner = Some(pid);
        events.push(GameEvent::PropertyBought {
            player: pid,
            space_idx,
            price,
        });
        self.advance_pending_or_finish(events);
        Ok(())
    }

    fn handle_decline_property(&mut self, events: &mut Vec<GameEvent>) -> Result<(), GameError> {
        let space_idx = match self.phase {
            TurnPhase::AwaitingBuyOrAuction { space_idx } => space_idx,
            _ => return Err(GameError::InvalidPhase),
        };
        self.start_auction(space_idx, events);
        Ok(())
    }

    fn start_auction(&mut self, space_idx: usize, events: &mut Vec<GameEvent>) {
        let mut passed = [false; PLAYER_COUNT];
        for (i, p) in self.players.iter().enumerate() {
            if p.bankrupt {
                passed[i] = true;
            }
        }

        let starter = self.next_non_passed_bidder(self.current_player, &passed);
        self.phase = TurnPhase::Auction(AuctionState {
            space_idx,
            current_bid: 0,
            highest_bidder: None,
            current_bidder: starter,
            passed,
        });
        events.push(GameEvent::AuctionStarted { space_idx });
    }

    fn handle_place_bid(
        &mut self,
        bidder: PlayerId,
        amount: u32,
        events: &mut Vec<GameEvent>,
    ) -> Result<(), GameError> {
        let mut auction = match &self.phase {
            TurnPhase::Auction(a) => a.clone(),
            _ => return Err(GameError::InvalidPhase),
        };

        if self.players[bidder.0].bankrupt {
            return Err(GameError::BidderBankrupt);
        }
        if auction.passed[bidder.0] {
            return Err(GameError::BidderAlreadyPassed);
        }
        if auction.current_bidder != bidder {
            return Err(GameError::NotYourTurn);
        }
        let min_bid = if auction.highest_bidder.is_some() {
            auction.current_bid + 1
        } else {
            1
        };
        if amount < min_bid {
            return Err(GameError::InvalidBid);
        }
        if self.players[bidder.0].cash < amount {
            return Err(GameError::InsufficientFunds);
        }

        auction.current_bid = amount;
        auction.highest_bidder = Some(bidder);
        events.push(GameEvent::AuctionBid {
            player: bidder,
            space_idx: auction.space_idx,
            amount,
        });

        let remaining = auction.passed.iter().filter(|&&p| !p).count();
        if remaining <= 1 {
            self.finalize_auction(auction, events);
        } else {
            auction.current_bidder = self.next_non_passed_bidder(bidder, &auction.passed);
            self.phase = TurnPhase::Auction(auction);
        }
        Ok(())
    }

    fn handle_pass_auction(
        &mut self,
        bidder: PlayerId,
        events: &mut Vec<GameEvent>,
    ) -> Result<(), GameError> {
        let mut auction = match &self.phase {
            TurnPhase::Auction(a) => a.clone(),
            _ => return Err(GameError::InvalidPhase),
        };

        if self.players[bidder.0].bankrupt {
            return Err(GameError::BidderBankrupt);
        }
        if auction.passed[bidder.0] {
            return Err(GameError::BidderAlreadyPassed);
        }
        if auction.current_bidder != bidder {
            return Err(GameError::NotYourTurn);
        }

        auction.passed[bidder.0] = true;
        events.push(GameEvent::AuctionPassed {
            player: bidder,
            space_idx: auction.space_idx,
        });

        let remaining = auction.passed.iter().filter(|&&p| !p).count();
        if remaining == 0 || (remaining == 1 && auction.highest_bidder.is_some()) {
            self.finalize_auction(auction, events);
        } else {
            auction.current_bidder = self.next_non_passed_bidder(bidder, &auction.passed);
            self.phase = TurnPhase::Auction(auction);
        }
        Ok(())
    }

    fn finalize_auction(&mut self, auction: AuctionState, events: &mut Vec<GameEvent>) {
        if let Some(winner) = auction.highest_bidder {
            self.players[winner.0].cash -= auction.current_bid;
            self.properties[auction.space_idx].owner = Some(winner);
            events.push(GameEvent::AuctionWon {
                winner: Some(winner),
                space_idx: auction.space_idx,
                price: auction.current_bid,
            });
        } else {
            events.push(GameEvent::AuctionWon {
                winner: None,
                space_idx: auction.space_idx,
                price: 0,
            });
        }
        self.advance_pending_or_finish(events);
    }

    fn next_non_passed_bidder(&self, from: PlayerId, passed: &[bool; PLAYER_COUNT]) -> PlayerId {
        for offset in 1..=PLAYER_COUNT {
            let idx = (from.0 + offset) % PLAYER_COUNT;
            if !passed[idx] && !self.players[idx].bankrupt {
                return PlayerId(idx);
            }
        }
        from
    }

    fn managing_player_for_standard_phase(&self) -> Result<PlayerId, GameError> {
        match self.phase {
            TurnPhase::AwaitingRoll | TurnPhase::TurnComplete => Ok(self.current_player),
            _ => Err(GameError::InvalidPhase),
        }
    }

    fn managing_player_for_liquidation(&self) -> Result<PlayerId, GameError> {
        match &self.phase {
            TurnPhase::AwaitingRoll | TurnPhase::TurnComplete => Ok(self.current_player),
            TurnPhase::AwaitingDebtResolution(debt) => Ok(debt.debtor),
            _ => Err(GameError::InvalidPhase),
        }
    }

    fn handle_build_house(
        &mut self,
        space_idx: usize,
        events: &mut Vec<GameEvent>,
    ) -> Result<(), GameError> {
        let pid = self.managing_player_for_standard_phase()?;
        let street = BOARD[space_idx]
            .as_street()
            .ok_or(GameError::NotPurchasable)?;

        if self.properties[space_idx].owner != Some(pid) {
            return Err(GameError::NotOwner);
        }
        if !self.owns_full_group(pid, street.group) {
            return Err(GameError::IncompleteColorGroup);
        }
        if street
            .group
            .members()
            .iter()
            .any(|&i| self.properties[i].mortgaged)
        {
            return Err(GameError::GroupHasMortgagedProperty);
        }

        let current_level = self.properties[space_idx].buildings;
        if current_level >= 5 {
            return Err(GameError::MaxDevelopmentReached);
        }

        let min_level = street
            .group
            .members()
            .iter()
            .map(|&i| self.properties[i].buildings)
            .min()
            .unwrap();
        if current_level != min_level {
            return Err(GameError::UnevenBuilding);
        }

        let cost = street.group.house_cost();
        if self.players[pid.0].cash < cost {
            return Err(GameError::InsufficientFunds);
        }

        if current_level == 4 {
            if self.bank.hotels == 0 {
                return Err(GameError::InsufficientBankHotels);
            }
            self.bank.hotels -= 1;
            self.bank.houses += 4;
        } else {
            if self.bank.houses == 0 {
                return Err(GameError::InsufficientBankHouses);
            }
            self.bank.houses -= 1;
        }

        self.players[pid.0].cash -= cost;
        self.properties[space_idx].buildings += 1;
        events.push(GameEvent::BuildingChanged {
            player: pid,
            space_idx,
            new_level: self.properties[space_idx].buildings,
        });
        Ok(())
    }

    fn handle_sell_building(
        &mut self,
        space_idx: usize,
        events: &mut Vec<GameEvent>,
    ) -> Result<(), GameError> {
        let pid = self.managing_player_for_liquidation()?;
        let street = BOARD[space_idx]
            .as_street()
            .ok_or(GameError::NotPurchasable)?;

        if self.properties[space_idx].owner != Some(pid) {
            return Err(GameError::NotOwner);
        }

        let current_level = self.properties[space_idx].buildings;
        if current_level == 0 {
            return Err(GameError::NoBuildingsToSell);
        }

        let max_level = street
            .group
            .members()
            .iter()
            .map(|&i| self.properties[i].buildings)
            .max()
            .unwrap();
        if current_level != max_level {
            return Err(GameError::UnevenBuilding);
        }

        if current_level == 5 {
            if self.bank.houses < 4 {
                return Err(GameError::InsufficientBankHouses);
            }
            self.bank.houses -= 4;
            self.bank.hotels += 1;
        } else {
            self.bank.houses += 1;
        }

        self.properties[space_idx].buildings -= 1;
        self.players[pid.0].cash += street.group.house_cost() / 2;
        events.push(GameEvent::BuildingChanged {
            player: pid,
            space_idx,
            new_level: self.properties[space_idx].buildings,
        });
        Ok(())
    }

    fn handle_liquidate_group_buildings(
        &mut self,
        group: ColorGroup,
        events: &mut Vec<GameEvent>,
    ) -> Result<(), GameError> {
        let pid = self.managing_player_for_liquidation()?;
        if !self.owns_full_group(pid, group) {
            return Err(GameError::IncompleteColorGroup);
        }
        let any_buildings = group
            .members()
            .iter()
            .any(|&i| self.properties[i].buildings > 0);
        if !any_buildings {
            return Err(GameError::NoBuildingsToSell);
        }

        let refund_per_level = group.house_cost() / 2;
        for &idx in group.members() {
            let level = self.properties[idx].buildings;
            if level == 0 {
                continue;
            }
            if level == 5 {
                self.bank.hotels += 1;
            } else {
                self.bank.houses += level;
            }
            self.properties[idx].buildings = 0;
            self.players[pid.0].cash += level as u32 * refund_per_level;
            events.push(GameEvent::BuildingChanged {
                player: pid,
                space_idx: idx,
                new_level: 0,
            });
        }
        Ok(())
    }

    fn handle_mortgage_property(
        &mut self,
        space_idx: usize,
        events: &mut Vec<GameEvent>,
    ) -> Result<(), GameError> {
        let pid = self.managing_player_for_liquidation()?;
        let mortgage_value = BOARD[space_idx]
            .mortgage_value()
            .ok_or(GameError::NotPurchasable)?;

        if self.properties[space_idx].owner != Some(pid) {
            return Err(GameError::NotOwner);
        }
        if self.properties[space_idx].mortgaged {
            return Err(GameError::PropertyMortgaged);
        }
        if let Some(street) = BOARD[space_idx].as_street() {
            if street
                .group
                .members()
                .iter()
                .any(|&i| self.properties[i].buildings > 0)
            {
                return Err(GameError::GroupHasBuildings);
            }
        }

        self.properties[space_idx].mortgaged = true;
        self.players[pid.0].cash += mortgage_value;
        events.push(GameEvent::PropertyMortgaged {
            player: pid,
            space_idx,
            cash_received: mortgage_value,
        });
        Ok(())
    }

    fn handle_unmortgage_property(
        &mut self,
        space_idx: usize,
        events: &mut Vec<GameEvent>,
    ) -> Result<(), GameError> {
        let pid = self.managing_player_for_standard_phase()?;
        let cost = BOARD[space_idx]
            .unmortgage_cost()
            .ok_or(GameError::NotPurchasable)?;

        if self.properties[space_idx].owner != Some(pid) {
            return Err(GameError::NotOwner);
        }
        if !self.properties[space_idx].mortgaged {
            return Err(GameError::PropertyNotMortgaged);
        }
        if self.players[pid.0].cash < cost {
            return Err(GameError::InsufficientFunds);
        }

        self.players[pid.0].cash -= cost;
        self.properties[space_idx].mortgaged = false;
        events.push(GameEvent::PropertyUnmortgaged {
            player: pid,
            space_idx,
            cost,
        });
        Ok(())
    }

    fn handle_pay_debt(&mut self, events: &mut Vec<GameEvent>) -> Result<(), GameError> {
        let debt = match self.phase {
            TurnPhase::AwaitingDebtResolution(d) => d,
            _ => return Err(GameError::InvalidPhase),
        };
        if self.players[debt.debtor.0].cash < debt.amount_owed {
            return Err(GameError::InsufficientFunds);
        }

        self.players[debt.debtor.0].cash -= debt.amount_owed;
        if let Creditor::Player(to) = debt.creditor {
            self.players[to.0].cash += debt.amount_owed;
        }
        events.push(GameEvent::DebtSettled {
            debtor: debt.debtor,
            creditor: debt.creditor,
            amount: debt.amount_owed,
        });

        match debt.resume {
            ResumePhase::MoveAfterForcedBail { steps } => {
                self.move_player_by_steps(debt.debtor, steps as usize, true, events);
                let landed = self.players[debt.debtor.0].position;
                self.resolve_landing(debt.debtor, landed, steps, 1, None, events);
            }
            ResumePhase::AfterLanding => {
                self.advance_pending_or_finish(events);
            }
        }
        Ok(())
    }

    fn handle_declare_bankruptcy(&mut self, events: &mut Vec<GameEvent>) -> Result<(), GameError> {
        let debt = match self.phase {
            TurnPhase::AwaitingDebtResolution(d) => d,
            _ => return Err(GameError::InvalidPhase),
        };

        if self.max_recoverable_cash(debt.debtor) >= debt.amount_owed {
            return Err(GameError::CanCoverDebt);
        }

        // Return any buildings held by debtor back to bank at 50% liquidation value first.
        for idx in 0..BOARD_SIZE {
            if self.properties[idx].owner == Some(debt.debtor) && self.properties[idx].buildings > 0
            {
                let level = self.properties[idx].buildings;
                if level == 5 {
                    self.bank.hotels += 1;
                } else {
                    self.bank.houses += level;
                }
                if let Some(street) = BOARD[idx].as_street() {
                    self.players[debt.debtor.0].cash +=
                        level as u32 * (street.group.house_cost() / 2);
                }
                self.properties[idx].buildings = 0;
            }
        }

        let remaining_cash = self.players[debt.debtor.0].cash;
        self.players[debt.debtor.0].cash = 0;
        let jail_cards: Vec<DeckKind> = self.players[debt.debtor.0].jail_cards.drain(..).collect();

        match debt.creditor {
            Creditor::Player(creditor_id) => {
                self.players[creditor_id.0].cash += remaining_cash;
                self.players[creditor_id.0].jail_cards.extend(jail_cards);
                for prop in &mut self.properties {
                    if prop.owner == Some(debt.debtor) {
                        prop.owner = Some(creditor_id);
                    }
                }
            }
            Creditor::Bank => {
                for deck_kind in jail_cards {
                    match deck_kind {
                        DeckKind::Chance => self.chance_deck.return_jail_card(),
                        DeckKind::CommunityChest => self.community_chest_deck.return_jail_card(),
                    }
                }
                for (idx, prop) in self.properties.iter_mut().enumerate() {
                    if prop.owner == Some(debt.debtor) {
                        prop.owner = None;
                        prop.mortgaged = false;
                        self.pending_auctions.push_back(idx);
                    }
                }
            }
        }

        self.players[debt.debtor.0].bankrupt = true;
        self.players[debt.debtor.0].in_jail = false;
        self.players[debt.debtor.0].jail_turns = 0;
        self.players[debt.debtor.0].consecutive_doubles = 0;
        events.push(GameEvent::PlayerBankrupt {
            player: debt.debtor,
            creditor: debt.creditor,
        });

        // Drop any queued debts owed by or to the newly bankrupt player.
        self.pending_debts.retain(|d| {
            d.debtor != debt.debtor
                && !matches!(d.creditor, Creditor::Player(c) if c == debt.debtor)
        });

        if self.active_player_count() == 1 {
            let winner = self
                .players
                .iter()
                .find(|p| !p.bankrupt)
                .expect("exactly one active player must remain")
                .id;
            self.pending_debts.clear();
            self.pending_auctions.clear();
            self.phase = TurnPhase::GameOver { winner };
            events.push(GameEvent::GameWon { winner });
            return Ok(());
        }

        self.advance_pending_or_finish(events);
        Ok(())
    }

    fn advance_pending_or_finish(&mut self, events: &mut Vec<GameEvent>) {
        if let Some(debt) = self.pending_debts.pop_front() {
            self.phase = TurnPhase::AwaitingDebtResolution(debt);
            return;
        }
        if let Some(space_idx) = self.pending_auctions.pop_front() {
            self.start_auction(space_idx, events);
            return;
        }
        self.finish_landing_or_continue(events);
    }

    fn finish_landing_or_continue(&mut self, _events: &mut [GameEvent]) {
        let current = &self.players[self.current_player.0];
        if !current.bankrupt && !current.in_jail && current.consecutive_doubles > 0 {
            self.phase = TurnPhase::AwaitingRoll;
        } else {
            self.phase = TurnPhase::TurnComplete;
        }
    }

    fn handle_propose_trade(&mut self, offer: TradeOffer) -> Result<(), GameError> {
        let return_to = match self.phase {
            TurnPhase::AwaitingRoll => TradeReturnPhase::AwaitingRoll,
            TurnPhase::TurnComplete => TradeReturnPhase::TurnComplete,
            _ => return Err(GameError::InvalidPhase),
        };

        if offer.from != self.current_player
            || offer.to == offer.from
            || offer.to.0 >= PLAYER_COUNT
            || self.players[offer.from.0].bankrupt
            || self.players[offer.to.0].bankrupt
        {
            return Err(GameError::InvalidTrade);
        }

        if offer.offer_properties.is_empty()
            && offer.request_properties.is_empty()
            && offer.offer_cash == 0
            && offer.request_cash == 0
            && offer.offer_jail_cards == 0
            && offer.request_jail_cards == 0
        {
            return Err(GameError::InvalidTrade);
        }

        if self.players[offer.from.0].cash < offer.offer_cash
            || self.players[offer.to.0].cash < offer.request_cash
            || self.players[offer.from.0].jail_cards.len() < offer.offer_jail_cards as usize
            || self.players[offer.to.0].jail_cards.len() < offer.request_jail_cards as usize
        {
            return Err(GameError::InsufficientFunds);
        }

        self.validate_trade_property_list(&offer.offer_properties, offer.from)?;
        self.validate_trade_property_list(&offer.request_properties, offer.to)?;

        self.trades_attempted_this_turn = self.trades_attempted_this_turn.saturating_add(1);
        self.phase = TurnPhase::AwaitingTradeResponse { offer, return_to };
        Ok(())
    }

    fn validate_trade_property_list(
        &self,
        list: &[usize],
        expected_owner: PlayerId,
    ) -> Result<(), GameError> {
        for (i, &idx) in list.iter().enumerate() {
            if idx >= BOARD_SIZE || list[..i].contains(&idx) {
                return Err(GameError::InvalidTrade);
            }
            if self.properties[idx].owner != Some(expected_owner) {
                return Err(GameError::NotOwner);
            }
            if let Some(street) = BOARD[idx].as_street() {
                if street
                    .group
                    .members()
                    .iter()
                    .any(|&m| self.properties[m].buildings > 0)
                {
                    return Err(GameError::GroupHasBuildings);
                }
            }
        }
        Ok(())
    }

    fn handle_accept_trade(&mut self, events: &mut Vec<GameEvent>) -> Result<(), GameError> {
        let (offer, return_to) = match &self.phase {
            TurnPhase::AwaitingTradeResponse { offer, return_to } => (offer.clone(), *return_to),
            _ => return Err(GameError::InvalidPhase),
        };

        self.players[offer.from.0].cash -= offer.offer_cash;
        self.players[offer.to.0].cash += offer.offer_cash;
        self.players[offer.to.0].cash -= offer.request_cash;
        self.players[offer.from.0].cash += offer.request_cash;

        for idx in offer.offer_properties {
            self.properties[idx].owner = Some(offer.to);
        }
        for idx in offer.request_properties {
            self.properties[idx].owner = Some(offer.from);
        }
        for _ in 0..offer.offer_jail_cards {
            if let Some(card) = self.players[offer.from.0].jail_cards.pop() {
                self.players[offer.to.0].jail_cards.push(card);
            }
        }
        for _ in 0..offer.request_jail_cards {
            if let Some(card) = self.players[offer.to.0].jail_cards.pop() {
                self.players[offer.from.0].jail_cards.push(card);
            }
        }

        events.push(GameEvent::TradeAccepted {
            from: offer.from,
            to: offer.to,
        });
        self.phase = match return_to {
            TradeReturnPhase::AwaitingRoll => TurnPhase::AwaitingRoll,
            TradeReturnPhase::TurnComplete => TurnPhase::TurnComplete,
        };
        Ok(())
    }

    fn handle_reject_trade(&mut self, events: &mut Vec<GameEvent>) -> Result<(), GameError> {
        let (from, to, return_to) = match &self.phase {
            TurnPhase::AwaitingTradeResponse { offer, return_to } => {
                (offer.from, offer.to, *return_to)
            }
            _ => return Err(GameError::InvalidPhase),
        };
        events.push(GameEvent::TradeRejected { from, to });
        self.phase = match return_to {
            TradeReturnPhase::AwaitingRoll => TurnPhase::AwaitingRoll,
            TradeReturnPhase::TurnComplete => TurnPhase::TurnComplete,
        };
        Ok(())
    }

    fn handle_end_turn(&mut self) -> Result<(), GameError> {
        if self.phase != TurnPhase::TurnComplete {
            return Err(GameError::InvalidPhase);
        }

        for offset in 1..=PLAYER_COUNT {
            let idx = (self.current_player.0 + offset) % PLAYER_COUNT;
            if !self.players[idx].bankrupt {
                self.current_player = PlayerId(idx);
                self.turn_number += 1;
                self.trades_attempted_this_turn = 0;
                self.phase = TurnPhase::AwaitingRoll;
                return Ok(());
            }
        }
        Err(GameError::GameAlreadyOver)
    }
}
