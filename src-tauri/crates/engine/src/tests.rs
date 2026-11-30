use crate::board::{
    ColorGroup, SpaceKind, BOARD, BOARD_SIZE, FREE_PARKING_SPACE, GO_SPACE, GO_TO_JAIL_SPACE,
    JAIL_SPACE,
};
use crate::cards::{DeckKind, CHANCE_CARDS, COMMUNITY_CHEST_CARDS};
use crate::engine::GameState;
use crate::types::{
    Creditor, Difficulty, GameAction, GameError, GameEvent, PlayerConfig, PlayerId, SeatKind,
    TurnPhase, GO_SALARY, INITIAL_BANK_HOTELS, INITIAL_BANK_HOUSES, STARTING_CASH,
};

fn default_configs() -> Vec<PlayerConfig> {
    vec![
        PlayerConfig {
            name: "Player".into(),
            seat: SeatKind::Human,
        },
        PlayerConfig {
            name: "Bot Easy".into(),
            seat: SeatKind::Ai(Difficulty::Easy),
        },
        PlayerConfig {
            name: "Bot Medium".into(),
            seat: SeatKind::Ai(Difficulty::Medium),
        },
        PlayerConfig {
            name: "Bot Hard".into(),
            seat: SeatKind::Ai(Difficulty::Hard),
        },
    ]
}

fn new_test_game() -> GameState {
    GameState::new(42, default_configs()).expect("valid 1-human + 3-AI config")
}

#[test]
fn validates_player_count_and_single_human_seat() {
    let mut too_few = default_configs();
    too_few.pop();
    assert_eq!(
        GameState::new(1, too_few).unwrap_err(),
        GameError::InvalidPlayerCount
    );

    let all_ai = vec![
        PlayerConfig {
            name: "A".into(),
            seat: SeatKind::Ai(Difficulty::Easy),
        },
        PlayerConfig {
            name: "B".into(),
            seat: SeatKind::Ai(Difficulty::Medium),
        },
        PlayerConfig {
            name: "C".into(),
            seat: SeatKind::Ai(Difficulty::Hard),
        },
        PlayerConfig {
            name: "D".into(),
            seat: SeatKind::Ai(Difficulty::Easy),
        },
    ];
    assert_eq!(
        GameState::new(1, all_ai).unwrap_err(),
        GameError::InvalidSeatLayout
    );

    let two_humans = vec![
        PlayerConfig {
            name: "H1".into(),
            seat: SeatKind::Human,
        },
        PlayerConfig {
            name: "H2".into(),
            seat: SeatKind::Human,
        },
        PlayerConfig {
            name: "A1".into(),
            seat: SeatKind::Ai(Difficulty::Medium),
        },
        PlayerConfig {
            name: "A2".into(),
            seat: SeatKind::Ai(Difficulty::Hard),
        },
    ];
    assert_eq!(
        GameState::new(1, two_humans).unwrap_err(),
        GameError::InvalidSeatLayout
    );
}

#[test]
fn board_and_decks_match_standard_counts() {
    assert_eq!(BOARD.len(), BOARD_SIZE);
    for (idx, space) in BOARD.iter().enumerate() {
        assert_eq!(space.index, idx);
    }
    let streets = BOARD
        .iter()
        .filter(|s| matches!(s.kind, SpaceKind::Street(_)))
        .count();
    let transits = BOARD
        .iter()
        .filter(|s| matches!(s.kind, SpaceKind::Transit { .. }))
        .count();
    let utilities = BOARD
        .iter()
        .filter(|s| matches!(s.kind, SpaceKind::Utility { .. }))
        .count();
    assert_eq!(streets, 22);
    assert_eq!(transits, 4);
    assert_eq!(utilities, 2);
    assert_eq!(CHANCE_CARDS.len(), 16);
    assert_eq!(COMMUNITY_CHEST_CARDS.len(), 16);

    let game = new_test_game();
    assert_eq!(game.bank.houses, INITIAL_BANK_HOUSES);
    assert_eq!(game.bank.hotels, INITIAL_BANK_HOTELS);
    assert_eq!(game.players[0].cash, STARTING_CASH);
}

#[test]
fn movement_go_salary_and_three_doubles_to_jail() {
    let mut game = new_test_game();
    game.players[0].position = 37;

    // Roll 2+3=5 -> passes GO (42 % 40 = 2, Community Chest; force harmless card first)
    game.community_chest_deck
        .set_order(vec![COMMUNITY_CHEST_CARDS[1]]); // +$200 bank audit
    let events = game.apply_forced_roll(2, 3).unwrap();
    assert_eq!(game.players[0].position, 2);
    assert_eq!(game.players[0].cash, STARTING_CASH + GO_SALARY + 200);
    assert!(events.contains(&GameEvent::PassedGo {
        player: PlayerId(0),
        amount: GO_SALARY
    }));
    assert_eq!(game.phase, TurnPhase::TurnComplete);
    game.apply_action(GameAction::EndTurn).unwrap();
    assert_eq!(game.current_player, PlayerId(1));

    // Player 1 rolls 3 consecutive doubles -> straight to Jail on 3rd double
    game.apply_forced_roll(3, 3).unwrap(); // to space 6 (Lantern Row)
    game.apply_action(GameAction::BuyProperty).unwrap();
    assert_eq!(game.phase, TurnPhase::AwaitingRoll);

    game.apply_forced_roll(2, 2).unwrap(); // to space 10 (Just Visiting)
    assert_eq!(game.phase, TurnPhase::AwaitingRoll);
    assert!(!game.players[1].in_jail);

    let events = game.apply_forced_roll(4, 4).unwrap();
    assert_eq!(game.players[1].position, JAIL_SPACE);
    assert!(game.players[1].in_jail);
    assert_eq!(game.players[1].consecutive_doubles, 0);
    assert_eq!(game.phase, TurnPhase::TurnComplete);
    assert!(events.contains(&GameEvent::SentToJail {
        player: PlayerId(1)
    }));
}

#[test]
fn property_buying_and_open_auction_resolution() {
    let mut game = new_test_game();
    game.apply_forced_roll(1, 2).unwrap(); // space 3 (Brickworks Lane, $60)
    assert_eq!(game.phase, TurnPhase::AwaitingBuyOrAuction { space_idx: 3 });

    game.apply_action(GameAction::DeclineProperty).unwrap();
    assert!(matches!(game.phase, TurnPhase::Auction(_)));

    // Auction starter is Player 1 (next after declining Player 0).
    // P1 bids $40, P2 passes, P3 bids $55, P0 passes, P1 passes -> P3 wins for $55.
    game.apply_action(GameAction::PlaceBid {
        bidder: PlayerId(1),
        amount: 40,
    })
    .unwrap();
    assert_eq!(
        game.apply_action(GameAction::PlaceBid {
            bidder: PlayerId(0),
            amount: 50,
        })
        .unwrap_err(),
        GameError::NotYourTurn
    );
    game.apply_action(GameAction::PassAuction {
        bidder: PlayerId(2),
    })
    .unwrap();
    game.apply_action(GameAction::PlaceBid {
        bidder: PlayerId(3),
        amount: 55,
    })
    .unwrap();
    game.apply_action(GameAction::PassAuction {
        bidder: PlayerId(0),
    })
    .unwrap();
    let events = game
        .apply_action(GameAction::PassAuction {
            bidder: PlayerId(1),
        })
        .unwrap();

    assert_eq!(game.properties[3].owner, Some(PlayerId(3)));
    assert_eq!(game.players[3].cash, STARTING_CASH - 55);
    assert!(events.contains(&GameEvent::AuctionWon {
        winner: Some(PlayerId(3)),
        space_idx: 3,
        price: 55
    }));
    assert_eq!(game.phase, TurnPhase::TurnComplete);
}

#[test]
fn auction_with_all_passes_leaves_property_unowned() {
    let mut game = new_test_game();
    game.apply_forced_roll(1, 4).unwrap(); // space 5 (Northbound Station)
    game.apply_action(GameAction::DeclineProperty).unwrap();

    for pid in [PlayerId(1), PlayerId(2), PlayerId(3), PlayerId(0)] {
        game.apply_action(GameAction::PassAuction { bidder: pid })
            .unwrap();
    }

    assert_eq!(game.properties[5].owner, None);
    assert_eq!(game.phase, TurnPhase::TurnComplete);
}

#[test]
fn rent_calculation_covers_streets_monopoly_transits_utilities_and_mortgages() {
    let mut game = new_test_game();
    // Give Player 1 Brown group (1 & 3) and 2 Transits (5 & 15) and both Utilities (12 & 28).
    game.properties[1].owner = Some(PlayerId(1));
    game.properties[3].owner = Some(PlayerId(1));
    game.properties[5].owner = Some(PlayerId(1));
    game.properties[15].owner = Some(PlayerId(1));
    game.properties[12].owner = Some(PlayerId(1));
    game.properties[28].owner = Some(PlayerId(1));

    // Unimproved full Brown group doubles base rent ($2 -> $4 on space 1).
    assert_eq!(
        game.calculate_rent(1, PlayerId(0), 6, 1, None),
        Some((PlayerId(1), 4))
    );

    // 2 unmortgaged transits -> $50.
    assert_eq!(
        game.calculate_rent(5, PlayerId(0), 5, 1, None),
        Some((PlayerId(1), 50))
    );

    // Mortgage one transit -> remaining unmortgaged transit charges $25; mortgaged charges None ($0).
    game.properties[15].mortgaged = true;
    assert_eq!(
        game.calculate_rent(5, PlayerId(0), 5, 1, None),
        Some((PlayerId(1), 25))
    );
    assert_eq!(game.calculate_rent(15, PlayerId(0), 5, 1, None), None);

    // Both utilities unmortgaged -> 10x dice roll.
    assert_eq!(
        game.calculate_rent(12, PlayerId(0), 9, 1, None),
        Some((PlayerId(1), 90))
    );
    game.properties[28].mortgaged = true;
    assert_eq!(
        game.calculate_rent(12, PlayerId(0), 9, 1, None),
        Some((PlayerId(1), 36))
    );
}

#[test]
fn even_building_limits_bank_supply_and_mortgaging() {
    let mut game = new_test_game();
    game.players[0].cash = 10_000;
    game.properties[1].owner = Some(PlayerId(0));

    // Must own full Brown group (1 & 3) before building.
    assert_eq!(
        game.apply_action(GameAction::BuildHouse { space_idx: 1 })
            .unwrap_err(),
        GameError::IncompleteColorGroup
    );

    game.properties[3].owner = Some(PlayerId(0));
    game.properties[3].mortgaged = true;
    assert_eq!(
        game.apply_action(GameAction::BuildHouse { space_idx: 1 })
            .unwrap_err(),
        GameError::GroupHasMortgagedProperty
    );
    game.properties[3].mortgaged = false;

    // Even-building: build 1 on space 1, cannot build 2nd on space 1 until space 3 has 1.
    game.apply_action(GameAction::BuildHouse { space_idx: 1 })
        .unwrap();
    assert_eq!(
        game.apply_action(GameAction::BuildHouse { space_idx: 1 })
            .unwrap_err(),
        GameError::UnevenBuilding
    );

    game.apply_action(GameAction::BuildHouse { space_idx: 3 })
        .unwrap();
    assert_eq!(game.bank.houses, INITIAL_BANK_HOUSES - 2);

    // Build both up to 4 houses, then upgrade space 1 to hotel (level 5) -> returns 4 houses to bank!
    for _ in 0..3 {
        game.apply_action(GameAction::BuildHouse { space_idx: 1 })
            .unwrap();
        game.apply_action(GameAction::BuildHouse { space_idx: 3 })
            .unwrap();
    }
    assert_eq!(game.bank.houses, INITIAL_BANK_HOUSES - 8);
    game.apply_action(GameAction::BuildHouse { space_idx: 1 })
        .unwrap();
    assert_eq!(game.properties[1].buildings, 5);
    assert_eq!(game.bank.hotels, INITIAL_BANK_HOTELS - 1);
    assert_eq!(game.bank.houses, INITIAL_BANK_HOUSES - 4);

    // Cannot mortgage while group has buildings.
    assert_eq!(
        game.apply_action(GameAction::MortgageProperty { space_idx: 3 })
            .unwrap_err(),
        GameError::GroupHasBuildings
    );

    // Exhaust bank houses to verify InsufficientBankHouses when downgrading hotel or building.
    game.bank.houses = 2;
    assert_eq!(
        game.apply_action(GameAction::SellBuilding { space_idx: 1 })
            .unwrap_err(),
        GameError::InsufficientBankHouses
    );

    // Liquidate entire group cleanly returns all hotels & houses.
    game.apply_action(GameAction::LiquidateGroupBuildings {
        group: ColorGroup::Brown,
    })
    .unwrap();
    assert_eq!(game.properties[1].buildings, 0);
    assert_eq!(game.properties[3].buildings, 0);
    assert_eq!(game.bank.hotels, INITIAL_BANK_HOTELS);
    assert_eq!(game.bank.houses, 2 + 4);

    // Mortgage & Unmortgage (Brown street $60 -> mortgage $30, unmortgage $33).
    let cash_before = game.players[0].cash;
    game.apply_action(GameAction::MortgageProperty { space_idx: 1 })
        .unwrap();
    assert_eq!(game.players[0].cash, cash_before + 30);
    game.apply_action(GameAction::UnmortgageProperty { space_idx: 1 })
        .unwrap();
    assert_eq!(game.players[0].cash, cash_before - 3);
}

#[test]
fn jail_entry_card_bail_and_forced_exit_with_debt() {
    let mut game = new_test_game();
    // Land on Go to Jail (30) even with doubles -> no extra roll, jailed at 10.
    game.players[0].position = 24;
    game.apply_forced_roll(3, 3).unwrap();
    assert_eq!(game.players[0].position, JAIL_SPACE);
    assert!(game.players[0].in_jail);
    assert_eq!(game.phase, TurnPhase::TurnComplete);
    game.apply_action(GameAction::EndTurn).unwrap();

    // Give Player 1 a Get Out of Jail Free card and put them in Jail.
    game.players[1].in_jail = true;
    game.players[1].position = JAIL_SPACE;
    game.players[1].jail_cards.push(DeckKind::Chance);
    let chance_len_before = game.chance_deck.len();

    game.apply_action(GameAction::UseJailCard).unwrap();
    assert!(!game.players[1].in_jail);
    assert_eq!(game.chance_deck.len(), chance_len_before + 1);
    game.apply_forced_roll(2, 3).unwrap();
    assert_eq!(game.players[1].position, 15);
    game.apply_action(GameAction::BuyProperty).unwrap();
    game.apply_action(GameAction::EndTurn).unwrap();

    // Player 2 fails 3 rolls in jail with only $10 cash and owns Foundry Alley (1, mortgage $30) + Brickworks Lane (3, mortgage $30).
    game.players[2].in_jail = true;
    game.players[2].position = JAIL_SPACE;
    game.players[2].cash = 10;
    game.properties[1].owner = Some(PlayerId(2));

    // Turn 1 fail
    game.apply_forced_roll(1, 2).unwrap();
    assert!(game.players[2].in_jail);
    assert_eq!(game.players[2].jail_turns, 1);
    game.apply_action(GameAction::EndTurn).unwrap();

    // Cycle turns back to Player 2
    game.current_player = PlayerId(2);
    game.phase = TurnPhase::AwaitingRoll;
    game.apply_forced_roll(1, 3).unwrap(); // Turn 2 fail
    assert_eq!(game.players[2].jail_turns, 2);

    game.phase = TurnPhase::AwaitingRoll;
    // Turn 3 fail (2+4=6, lands on 16 Amberwood Street after paying $50 bail) -> insufficient funds ($10 < $50)!
    game.properties[1].mortgage_test_setup();
    game.apply_forced_roll(2, 4).unwrap();
    assert!(!game.players[2].in_jail);
    assert!(matches!(game.phase, TurnPhase::AwaitingDebtResolution(_)));

    // Give Player 2 one more property to mortgage for $50 total cash, pay bail, and auto-move 6 spaces to 16.
    game.properties[3].owner = Some(PlayerId(2));
    game.apply_action(GameAction::MortgageProperty { space_idx: 1 })
        .unwrap(); // +$30 -> $40
    game.apply_action(GameAction::MortgageProperty { space_idx: 3 })
        .unwrap(); // +$30 -> $70
    game.apply_action(GameAction::PayDebt).unwrap();
    assert_eq!(game.players[2].cash, 20);
    assert_eq!(game.players[2].position, 16);
    assert_eq!(
        game.phase,
        TurnPhase::AwaitingBuyOrAuction { space_idx: 16 }
    );
}

#[test]
fn chance_cards_movement_repairs_and_player_transfers() {
    let mut game = new_test_game();
    // Test Chance: MoveBack(3) from space 7 -> lands on space 4 (City Income Tax $200).
    game.chance_deck.set_order(vec![CHANCE_CARDS[8]]); // MoveBack(3)
    game.apply_forced_roll(3, 4).unwrap(); // lands on 7 (Chance)
    assert_eq!(game.players[0].position, 4);
    assert_eq!(game.players[0].cash, STARTING_CASH - 200);
    game.apply_action(GameAction::EndTurn).unwrap();

    // Test Chance: AdvanceToNearest(Transit) pays 2x transit rent if owned.
    game.properties[15].owner = Some(PlayerId(0)); // Eastgate Terminal
    game.properties[25].owner = Some(PlayerId(0)); // Southbound Station -> 2 stations => normal $50 => 2x = $100!
    game.chance_deck.set_order(vec![CHANCE_CARDS[4]]); // AdvanceToNearest(Transit)
    let p0_cash = game.players[0].cash;
    let p1_cash = game.players[1].cash;
    // Start from 15 + roll 3+4 = 22 (Chance), nearest transit is 25.
    game.players[1].position = 15;
    game.apply_forced_roll(3, 4).unwrap();
    assert_eq!(game.players[1].position, 25);
    assert_eq!(game.players[1].cash, p1_cash - 100);
    assert_eq!(game.players[0].cash, p0_cash + 100);

    // Test Repairs card ($40/house, $115/hotel).
    game.current_player = PlayerId(0);
    game.phase = TurnPhase::AwaitingRoll;
    game.properties[1].owner = Some(PlayerId(0));
    game.properties[1].buildings = 2; // 2 houses -> $80 at $40/house
    game.properties[3].owner = Some(PlayerId(0));
    game.properties[3].buildings = 5; // 1 hotel -> $115 at $115/hotel
    game.community_chest_deck
        .set_order(vec![COMMUNITY_CHEST_CARDS[14]]); // Repairs: 40/house, 115/hotel
    let cash_before = game.players[0].cash;
    // Land on space 17 (Community Chest) from space 12 with 2+3=5.
    game.players[0].position = 12;
    game.apply_forced_roll(2, 3).unwrap();
    assert_eq!(game.players[0].position, 17);
    assert_eq!(game.players[0].cash, cash_before - (80 + 115));

    // Test CollectFromEachPlayer ($50) with one cash-short opponent triggering DebtResolution.
    game.current_player = PlayerId(0);
    game.phase = TurnPhase::AwaitingRoll;
    game.players[0].position = 12;
    game.players[1].cash = 500;
    game.players[2].cash = 10; // Cannot pay $50 immediately
    game.players[3].cash = 500;
    game.community_chest_deck
        .set_order(vec![COMMUNITY_CHEST_CARDS[6]]); // Collect $50 from each opponent
    let p0_before = game.players[0].cash;
    game.apply_forced_roll(2, 3).unwrap();
    assert_eq!(game.players[0].cash, p0_before + 100); // P1 and P3 paid immediately
    assert!(matches!(
        game.phase,
        TurnPhase::AwaitingDebtResolution(d) if d.debtor == PlayerId(2) && d.creditor == Creditor::Player(PlayerId(0)) && d.amount_owed == 50
    ));
}

#[test]
fn bankruptcy_transfers_assets_and_declares_victory_when_last_player_remains() {
    let mut game = new_test_game();

    // Give Player 1 a mortgaged property, an unmortgaged property, $20 cash, and a Jail card.
    game.players[1].cash = 20;
    game.players[1].jail_cards.push(DeckKind::Chance);
    game.properties[1].owner = Some(PlayerId(1));
    game.properties[1].mortgaged = true;
    game.properties[6].owner = Some(PlayerId(1));

    // Player 0 owns Capital Street (39) with a hotel (rent $2000).
    game.properties[37].owner = Some(PlayerId(0));
    game.properties[39].owner = Some(PlayerId(0));
    game.properties[39].buildings = 5;

    // Player 1 lands on Capital Street -> owes $2000; max recoverable = $20 + $50 (Lantern Row) = $70.
    game.current_player = PlayerId(1);
    game.players[1].position = 33;
    game.apply_forced_roll(2, 4).unwrap();
    assert_eq!(
        game.phase,
        TurnPhase::AwaitingDebtResolution(crate::types::DebtState {
            debtor: PlayerId(1),
            creditor: Creditor::Player(PlayerId(0)),
            amount_owed: 2000,
            resume: crate::types::ResumePhase::AfterLanding,
        })
    );

    let p0_cash_before = game.players[0].cash;
    game.apply_action(GameAction::DeclareBankruptcy).unwrap();

    assert!(game.players[1].bankrupt);
    assert_eq!(game.players[0].cash, p0_cash_before + 20);
    assert_eq!(game.properties[1].owner, Some(PlayerId(0)));
    assert!(game.properties[1].mortgaged);
    assert_eq!(game.properties[6].owner, Some(PlayerId(0)));
    assert_eq!(game.players[0].jail_cards, vec![DeckKind::Chance]);
    assert_eq!(game.active_player_count(), 3);

    // Cannot forfeit if debt is coverable.
    game.current_player = PlayerId(2);
    game.players[2].position = 33;
    game.players[2].cash = 2500;
    game.phase = TurnPhase::AwaitingRoll;
    game.apply_forced_roll(2, 4).unwrap(); // pays $2000 cleanly!
    assert_eq!(game.players[2].cash, 500);

    // Now bankrupt Player 2 and Player 3 to Bank and Creditor to verify GameOver!
    game.players[2].cash = 10;
    game.players[2].position = 33;
    game.phase = TurnPhase::AwaitingRoll;
    game.apply_forced_roll(2, 4).unwrap(); // owes $2000 to Player 0
    game.apply_action(GameAction::DeclareBankruptcy).unwrap();
    assert_eq!(game.active_player_count(), 2);

    // Bankrupt Player 3 to Bank (owns space 8 -> should trigger victory immediately without lingering auction!).
    game.properties[8].owner = Some(PlayerId(3));
    game.current_player = PlayerId(3);
    game.players[3].position = FREE_PARKING_SPACE;
    game.players[3].cash = 10;
    game.phase = TurnPhase::AwaitingRoll;
    // Land on space 38 (Luxury Assessment $100) from 32 with 2+4=6
    game.players[3].position = 32;
    let events = game.apply_forced_roll(2, 4).unwrap();
    assert!(events.contains(&GameEvent::DebtRaised {
        debtor: PlayerId(3),
        creditor: Creditor::Bank,
        amount: 100
    }));
    // Space 8 mortgage is $50; $10 + $50 = $60 < $100 -> truly insolvent!
    let events = game.apply_action(GameAction::DeclareBankruptcy).unwrap();
    assert_eq!(game.active_player_count(), 1);
    assert_eq!(
        game.phase,
        TurnPhase::GameOver {
            winner: PlayerId(0)
        }
    );
    assert!(events.contains(&GameEvent::GameWon {
        winner: PlayerId(0)
    }));
    assert_eq!(
        game.apply_action(GameAction::EndTurn).unwrap_err(),
        GameError::GameAlreadyOver
    );
}

#[test]
fn bank_bankruptcy_queues_auction_for_seized_properties() {
    let mut game = new_test_game();
    game.properties[11].owner = Some(PlayerId(1)); // Rosewood Square ($140, mortgage $70)
    game.players[1].cash = 10;
    game.current_player = PlayerId(1);
    game.players[1].position = 32;
    game.apply_forced_roll(2, 4).unwrap(); // space 38 Luxury Tax $100 ($10 + $70 = $80 < $100)

    let events = game.apply_action(GameAction::DeclareBankruptcy).unwrap();
    assert!(events.contains(&GameEvent::PlayerBankrupt {
        player: PlayerId(1),
        creditor: Creditor::Bank,
    }));
    assert_eq!(game.properties[11].owner, None);
    assert!(matches!(
        game.phase,
        TurnPhase::Auction(ref a) if a.space_idx == 11
    ));
}

trait TestPropExt {
    fn mortgage_test_setup(&mut self);
}

impl TestPropExt for crate::types::PropertyState {
    fn mortgage_test_setup(&mut self) {
        self.mortgaged = false;
        self.buildings = 0;
    }
}

#[test]
fn go_space_constant_is_zero() {
    assert_eq!(GO_SPACE, 0);
    assert_eq!(GO_TO_JAIL_SPACE, 30);
}

#[test]
fn trade_offer_accept_and_reject_preserve_rules() {
    let mut game = new_test_game();
    game.properties[1].owner = Some(PlayerId(0));
    game.properties[3].owner = Some(PlayerId(1));

    let offer = crate::types::TradeOffer {
        from: PlayerId(0),
        to: PlayerId(1),
        offer_properties: vec![],
        request_properties: vec![3],
        offer_cash: 120,
        request_cash: 0,
        offer_jail_cards: 0,
        request_jail_cards: 0,
    };
    let p0_cash = game.players[0].cash;
    let p1_cash = game.players[1].cash;
    game.apply_action(GameAction::ProposeTrade(offer)).unwrap();
    assert_eq!(game.active_decision_maker(), Some(PlayerId(1)));
    game.apply_action(GameAction::AcceptTrade).unwrap();
    assert_eq!(game.properties[3].owner, Some(PlayerId(0)));
    assert_eq!(game.players[0].cash, p0_cash - 120);
    assert_eq!(game.players[1].cash, p1_cash + 120);
    assert_eq!(game.phase, TurnPhase::AwaitingRoll);

    // Reject restores phase cleanly without transferring.
    game.properties[6].owner = Some(PlayerId(2));
    game.apply_action(GameAction::ProposeTrade(crate::types::TradeOffer {
        from: PlayerId(0),
        to: PlayerId(2),
        offer_properties: vec![],
        request_properties: vec![6],
        offer_cash: 50,
        request_cash: 0,
        offer_jail_cards: 0,
        request_jail_cards: 0,
    }))
    .unwrap();
    game.apply_action(GameAction::RejectTrade).unwrap();
    assert_eq!(game.properties[6].owner, Some(PlayerId(2)));
    assert_eq!(game.phase, TurnPhase::AwaitingRoll);
}

#[test]
fn save_and_settings_json_round_trip_is_lossless() {
    let mut game = new_test_game();
    game.players[0].cash = 1234;
    game.players[0].jail_cards.push(DeckKind::Chance);
    game.properties[1].owner = Some(PlayerId(0));
    game.properties[3].owner = Some(PlayerId(0));
    game.properties[1].buildings = 2;
    game.properties[5].owner = Some(PlayerId(2));
    game.properties[5].mortgaged = true;
    game.last_roll = Some((4, 6));
    game.turn_number = 19;

    let json = game.to_json();
    let restored = GameState::from_json(&json).expect("valid saved game JSON");
    assert_eq!(restored.turn_number, 19);
    assert_eq!(restored.players, game.players);
    assert_eq!(restored.properties, game.properties);
    assert_eq!(restored.bank, game.bank);
    assert_eq!(restored.chance_deck.card_ids(), game.chance_deck.card_ids());
    assert_eq!(
        restored.community_chest_deck.card_ids(),
        game.community_chest_deck.card_ids()
    );
    assert_eq!(restored.phase, game.phase);
    assert_eq!(restored.last_roll, game.last_roll);
    assert_eq!(restored.rng.raw_state(), game.rng.raw_state());

    // LocalSettings round-trip
    let settings = crate::storage::LocalSettings::default();
    let settings_json = settings.to_json();
    let restored_settings =
        crate::storage::LocalSettings::from_json(&settings_json).expect("valid settings JSON");
    assert_eq!(restored_settings, settings);
}

#[test]
fn headless_ai_simulations_terminate_and_show_difficulty_skill_ordering() {
    use crate::ai::step_ai_once;

    // Run 60 rotated-seat matches pitting [Hard, Medium, Easy, Easy] to verify:
    // 1) Zero infinite loops / deadlocks (every match completes or progresses cleanly).
    // 2) Under identical rules & RNG, Hard outperforms Medium and Easy.
    let mut hard_wins = 0usize;
    let mut medium_wins = 0usize;
    let mut easy_wins = 0usize;
    let mut completed = 0usize;

    let seat_orders = [
        [
            Difficulty::Hard,
            Difficulty::Medium,
            Difficulty::Easy,
            Difficulty::Easy,
        ],
        [
            Difficulty::Easy,
            Difficulty::Hard,
            Difficulty::Medium,
            Difficulty::Easy,
        ],
        [
            Difficulty::Easy,
            Difficulty::Easy,
            Difficulty::Hard,
            Difficulty::Medium,
        ],
        [
            Difficulty::Medium,
            Difficulty::Easy,
            Difficulty::Easy,
            Difficulty::Hard,
        ],
    ];

    for match_idx in 0..60u64 {
        let order = seat_orders[(match_idx as usize) % seat_orders.len()];
        let configs = order
            .iter()
            .enumerate()
            .map(|(i, &d)| PlayerConfig {
                name: format!("AI-{i}-{d:?}"),
                seat: SeatKind::Ai(d),
            })
            .collect();

        let mut game = GameState::new_for_simulation(10_000 + match_idx * 37, configs);
        let mut steps = 0usize;
        while !matches!(game.phase, TurnPhase::GameOver { .. }) && steps < 4000 {
            let res = step_ai_once(&mut game).expect("AI action must always be valid");
            assert!(res.is_some(), "active AI seat must produce an action");
            steps += 1;
        }

        if let TurnPhase::GameOver { winner } = game.phase {
            completed += 1;
            match order[winner.0] {
                Difficulty::Hard => hard_wins += 1,
                Difficulty::Medium => medium_wins += 1,
                Difficulty::Easy => easy_wins += 1,
            }
        }
    }

    assert!(
        completed >= 45,
        "expected most matches to finish cleanly within 4000 steps; completed={completed}/60"
    );
    assert!(
        hard_wins > medium_wins && medium_wins >= (easy_wins / 2),
        "expected Hard > Medium >= Easy/2 (since 2 Easy seats per match); hard={hard_wins}, medium={medium_wins}, easy={easy_wins}, completed={completed}"
    );
    // Normalize per seat (1 Hard, 1 Medium, 2 Easy seats per match):
    let hard_rate = hard_wins as f64;
    let medium_rate = medium_wins as f64;
    let easy_per_seat_rate = (easy_wins as f64) / 2.0;
    assert!(
        hard_rate > medium_rate && medium_rate > easy_per_seat_rate,
        "expected per-seat win ordering Hard > Medium > Easy; hard={hard_rate}, medium={medium_rate}, easy_per_seat={easy_per_seat_rate}"
    );
}
