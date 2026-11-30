use std::collections::VecDeque;

use crate::rng::Rng;

/// Identifies which card deck a space or card belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeckKind {
    Chance,
    CommunityChest,
}

/// Target category for "advance to nearest" cards.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NearestKind {
    Transit,
    Utility,
}

/// Mechanics triggered when a Chance or Community Chest card is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardEffect {
    AdvanceTo { target: usize, collect_go: bool },
    AdvanceToNearest(NearestKind),
    MoveBack(usize),
    GoToJail,
    GetOutOfJailFree,
    CashFromBank(u32),
    CashToBank(u32),
    Repairs { per_house: u32, per_hotel: u32 },
    CollectFromEachPlayer(u32),
    PayEachPlayer(u32),
}

/// Definition of a drawable card with original flavor text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CardDef {
    pub id: u16,
    pub deck: DeckKind,
    pub description: &'static str,
    pub effect: CardEffect,
}

pub const CHANCE_CARDS: [CardDef; 16] = [
    CardDef {
        id: 101,
        deck: DeckKind::Chance,
        description: "Express route to GO. Collect $200.",
        effect: CardEffect::AdvanceTo {
            target: 0,
            collect_go: true,
        },
    },
    CardDef {
        id: 102,
        deck: DeckKind::Chance,
        description: "Advance to Grand Pier Road. If you pass GO, collect $200.",
        effect: CardEffect::AdvanceTo {
            target: 24,
            collect_go: true,
        },
    },
    CardDef {
        id: 103,
        deck: DeckKind::Chance,
        description: "Advance to Rosewood Square. If you pass GO, collect $200.",
        effect: CardEffect::AdvanceTo {
            target: 11,
            collect_go: true,
        },
    },
    CardDef {
        id: 104,
        deck: DeckKind::Chance,
        description: "Advance to the nearest Utility. If owned, roll dice and pay 10x total.",
        effect: CardEffect::AdvanceToNearest(NearestKind::Utility),
    },
    CardDef {
        id: 105,
        deck: DeckKind::Chance,
        description: "Advance to the nearest Transit Station. If owned, pay double fare.",
        effect: CardEffect::AdvanceToNearest(NearestKind::Transit),
    },
    CardDef {
        id: 106,
        deck: DeckKind::Chance,
        description: "Advance to the nearest Transit Station. If owned, pay double fare.",
        effect: CardEffect::AdvanceToNearest(NearestKind::Transit),
    },
    CardDef {
        id: 107,
        deck: DeckKind::Chance,
        description: "Municipal bond matures. Collect $50.",
        effect: CardEffect::CashFromBank(50),
    },
    CardDef {
        id: 108,
        deck: DeckKind::Chance,
        description: "Civic Pardon Warrant: keep until needed to leave Jail free.",
        effect: CardEffect::GetOutOfJailFree,
    },
    CardDef {
        id: 109,
        deck: DeckKind::Chance,
        description: "Detour! Move back 3 spaces.",
        effect: CardEffect::MoveBack(3),
    },
    CardDef {
        id: 110,
        deck: DeckKind::Chance,
        description: "Go directly to Jail. Do not pass GO, do not collect $200.",
        effect: CardEffect::GoToJail,
    },
    CardDef {
        id: 111,
        deck: DeckKind::Chance,
        description: "District maintenance levy: pay $25 per house and $100 per hotel.",
        effect: CardEffect::Repairs {
            per_house: 25,
            per_hotel: 100,
        },
    },
    CardDef {
        id: 112,
        deck: DeckKind::Chance,
        description: "Transit lane citation. Pay $15.",
        effect: CardEffect::CashToBank(15),
    },
    CardDef {
        id: 113,
        deck: DeckKind::Chance,
        description: "Take a train to Northbound Station. If you pass GO, collect $200.",
        effect: CardEffect::AdvanceTo {
            target: 5,
            collect_go: true,
        },
    },
    CardDef {
        id: 114,
        deck: DeckKind::Chance,
        description: "Stroll down to Capital Street.",
        effect: CardEffect::AdvanceTo {
            target: 39,
            collect_go: true,
        },
    },
    CardDef {
        id: 115,
        deck: DeckKind::Chance,
        description: "Elected Council Chair. Pay each active opponent $50.",
        effect: CardEffect::PayEachPlayer(50),
    },
    CardDef {
        id: 116,
        deck: DeckKind::Chance,
        description: "Urban renewal grant matures. Collect $150.",
        effect: CardEffect::CashFromBank(150),
    },
];

pub const COMMUNITY_CHEST_CARDS: [CardDef; 16] = [
    CardDef {
        id: 201,
        deck: DeckKind::CommunityChest,
        description: "Advance to GO. Collect $200.",
        effect: CardEffect::AdvanceTo {
            target: 0,
            collect_go: true,
        },
    },
    CardDef {
        id: 202,
        deck: DeckKind::CommunityChest,
        description: "Ledger audit in your favor. Collect $200.",
        effect: CardEffect::CashFromBank(200),
    },
    CardDef {
        id: 203,
        deck: DeckKind::CommunityChest,
        description: "Clinic visit co-pay. Pay $50.",
        effect: CardEffect::CashToBank(50),
    },
    CardDef {
        id: 204,
        deck: DeckKind::CommunityChest,
        description: "Local cooperative dividend. Collect $50.",
        effect: CardEffect::CashFromBank(50),
    },
    CardDef {
        id: 205,
        deck: DeckKind::CommunityChest,
        description: "Release Bond: keep until needed to leave Jail free.",
        effect: CardEffect::GetOutOfJailFree,
    },
    CardDef {
        id: 206,
        deck: DeckKind::CommunityChest,
        description: "Go directly to Jail. Do not pass GO, do not collect $200.",
        effect: CardEffect::GoToJail,
    },
    CardDef {
        id: 207,
        deck: DeckKind::CommunityChest,
        description: "Neighborhood street fair! Collect $50 from every opponent.",
        effect: CardEffect::CollectFromEachPlayer(50),
    },
    CardDef {
        id: 208,
        deck: DeckKind::CommunityChest,
        description: "Quarterly savings interest. Collect $100.",
        effect: CardEffect::CashFromBank(100),
    },
    CardDef {
        id: 209,
        deck: DeckKind::CommunityChest,
        description: "Tax refund processed. Collect $20.",
        effect: CardEffect::CashFromBank(20),
    },
    CardDef {
        id: 210,
        deck: DeckKind::CommunityChest,
        description: "Annual civic appreciation gift. Collect $10 from every opponent.",
        effect: CardEffect::CollectFromEachPlayer(10),
    },
    CardDef {
        id: 211,
        deck: DeckKind::CommunityChest,
        description: "Insurance rebate arrives. Collect $100.",
        effect: CardEffect::CashFromBank(100),
    },
    CardDef {
        id: 212,
        deck: DeckKind::CommunityChest,
        description: "Public hospital levy. Pay $100.",
        effect: CardEffect::CashToBank(100),
    },
    CardDef {
        id: 213,
        deck: DeckKind::CommunityChest,
        description: "Vocational academy tuition. Pay $50.",
        effect: CardEffect::CashToBank(50),
    },
    CardDef {
        id: 214,
        deck: DeckKind::CommunityChest,
        description: "Architectural consulting fee. Collect $25.",
        effect: CardEffect::CashFromBank(25),
    },
    CardDef {
        id: 215,
        deck: DeckKind::CommunityChest,
        description: "Streetlight & sidewalk assessment: pay $40 per house and $115 per hotel.",
        effect: CardEffect::Repairs {
            per_house: 40,
            per_hotel: 115,
        },
    },
    CardDef {
        id: 216,
        deck: DeckKind::CommunityChest,
        description: "City photography contest prize. Collect $10.",
        effect: CardEffect::CashFromBank(10),
    },
];

/// Shuffled queue of cards for one deck. Holdable Jail-free cards leave the queue while held.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeckState {
    pub kind: DeckKind,
    queue: VecDeque<CardDef>,
}

impl DeckState {
    /// Builds and shuffles a deck using the match RNG.
    pub fn new_shuffled(kind: DeckKind, rng: &mut Rng) -> Self {
        let mut cards: Vec<CardDef> = match kind {
            DeckKind::Chance => CHANCE_CARDS.to_vec(),
            DeckKind::CommunityChest => COMMUNITY_CHEST_CARDS.to_vec(),
        };
        rng.shuffle(&mut cards);
        Self {
            kind,
            queue: VecDeque::from(cards),
        }
    }

    /// Draws the top card. Non-holdable cards immediately cycle to the bottom.
    pub fn draw(&mut self) -> CardDef {
        let card = self
            .queue
            .pop_front()
            .expect("deck must always contain drawable cards");
        if card.effect != CardEffect::GetOutOfJailFree {
            self.queue.push_back(card);
        }
        card
    }

    /// Returns a held *Get Out of Jail Free* card to the bottom of its deck.
    pub fn return_jail_card(&mut self) {
        let card = match self.kind {
            DeckKind::Chance => CHANCE_CARDS
                .iter()
                .copied()
                .find(|c| c.effect == CardEffect::GetOutOfJailFree)
                .unwrap(),
            DeckKind::CommunityChest => COMMUNITY_CHEST_CARDS
                .iter()
                .copied()
                .find(|c| c.effect == CardEffect::GetOutOfJailFree)
                .unwrap(),
        };
        self.queue.push_back(card);
    }

    /// Returns remaining cards currently in the deck queue.
    pub fn len(&self) -> usize {
        self.queue.len()
    }

    /// Returns whether the deck queue has no cards left.
    pub fn is_empty(&self) -> bool {
        self.queue.is_empty()
    }

    /// Exports card IDs in queue order for lossless save serialization.
    pub fn card_ids(&self) -> Vec<u16> {
        self.queue.iter().map(|c| c.id).collect()
    }

    /// Rebuilds a deck queue from saved card IDs.
    pub fn from_card_ids(kind: DeckKind, ids: &[u16]) -> Result<Self, &'static str> {
        let catalog: &[CardDef] = match kind {
            DeckKind::Chance => &CHANCE_CARDS,
            DeckKind::CommunityChest => &COMMUNITY_CHEST_CARDS,
        };
        let mut queue = VecDeque::with_capacity(ids.len());
        for &id in ids {
            let card = catalog
                .iter()
                .copied()
                .find(|c| c.id == id)
                .ok_or("unknown card id in saved deck")?;
            queue.push_back(card);
        }
        Ok(Self { kind, queue })
    }

    /// Exposes queue order for deterministic unit testing.
    #[cfg(test)]
    pub fn set_order(&mut self, cards: Vec<CardDef>) {
        self.queue = VecDeque::from(cards);
    }
}
