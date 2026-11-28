use crate::cards::DeckKind;

pub const BOARD_SIZE: usize = 40;
pub const GO_SPACE: usize = 0;
pub const JAIL_SPACE: usize = 10;
pub const FREE_PARKING_SPACE: usize = 20;
pub const GO_TO_JAIL_SPACE: usize = 30;

pub const TRANSIT_SPACES: [usize; 4] = [5, 15, 25, 35];
pub const UTILITY_SPACES: [usize; 2] = [12, 28];

/// Color groups for buildable street properties.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ColorGroup {
    Brown,
    LightBlue,
    Pink,
    Orange,
    Red,
    Yellow,
    Green,
    DarkBlue,
}

impl ColorGroup {
    /// Returns all board space indices belonging to this color group.
    pub const fn members(self) -> &'static [usize] {
        match self {
            ColorGroup::Brown => &[1, 3],
            ColorGroup::LightBlue => &[6, 8, 9],
            ColorGroup::Pink => &[11, 13, 14],
            ColorGroup::Orange => &[16, 18, 19],
            ColorGroup::Red => &[21, 23, 24],
            ColorGroup::Yellow => &[26, 27, 29],
            ColorGroup::Green => &[31, 32, 34],
            ColorGroup::DarkBlue => &[37, 39],
        }
    }

    /// Returns the cost of building one house (or upgrading 4 houses to a hotel) in this group.
    pub const fn house_cost(self) -> u32 {
        match self {
            ColorGroup::Brown | ColorGroup::LightBlue => 50,
            ColorGroup::Pink | ColorGroup::Orange => 100,
            ColorGroup::Red | ColorGroup::Yellow => 150,
            ColorGroup::Green | ColorGroup::DarkBlue => 200,
        }
    }
}

/// Static data for a purchasable street deed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StreetDef {
    pub group: ColorGroup,
    pub price: u32,
    /// Rent tiers: `[base, 1 house, 2 houses, 3 houses, 4 houses, hotel]`.
    pub rents: [u32; 6],
}

/// Static category and parameters for each of the 40 board spaces.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpaceKind {
    Go,
    Street(StreetDef),
    Transit { price: u32 },
    Utility { price: u32 },
    Tax { amount: u32 },
    CardDraw(DeckKind),
    Jail,
    FreeParking,
    GoToJail,
}

/// Definition of a single board space.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpaceDef {
    pub index: usize,
    pub name: &'static str,
    pub kind: SpaceKind,
}

impl SpaceDef {
    /// Returns the purchase price if this space is purchasable (`Street`, `Transit`, or `Utility`).
    pub const fn purchase_price(&self) -> Option<u32> {
        match self.kind {
            SpaceKind::Street(s) => Some(s.price),
            SpaceKind::Transit { price } | SpaceKind::Utility { price } => Some(price),
            _ => None,
        }
    }

    /// Returns the mortgage payout (50% of purchase price) if this space is purchasable.
    pub const fn mortgage_value(&self) -> Option<u32> {
        match self.purchase_price() {
            Some(p) => Some(p / 2),
            None => None,
        }
    }

    /// Returns the unmortgage cost (mortgage value + 10% rounded up).
    pub const fn unmortgage_cost(&self) -> Option<u32> {
        match self.mortgage_value() {
            Some(m) => Some((m * 11 + 9) / 10),
            None => None,
        }
    }

    /// Returns the `StreetDef` if this space is a street.
    pub const fn as_street(&self) -> Option<StreetDef> {
        match self.kind {
            SpaceKind::Street(s) => Some(s),
            _ => None,
        }
    }
}

const fn street(
    index: usize,
    name: &'static str,
    group: ColorGroup,
    price: u32,
    rents: [u32; 6],
) -> SpaceDef {
    SpaceDef {
        index,
        name,
        kind: SpaceKind::Street(StreetDef {
            group,
            price,
            rents,
        }),
    }
}

/// Classic 40-space Capital Street board with original property names and balanced economics.
pub const BOARD: [SpaceDef; BOARD_SIZE] = [
    SpaceDef {
        index: 0,
        name: "GO",
        kind: SpaceKind::Go,
    },
    street(
        1,
        "Foundry Alley",
        ColorGroup::Brown,
        60,
        [2, 10, 30, 90, 160, 250],
    ),
    SpaceDef {
        index: 2,
        name: "Community Chest",
        kind: SpaceKind::CardDraw(DeckKind::CommunityChest),
    },
    street(
        3,
        "Brickworks Lane",
        ColorGroup::Brown,
        60,
        [4, 20, 60, 180, 320, 450],
    ),
    SpaceDef {
        index: 4,
        name: "City Income Tax",
        kind: SpaceKind::Tax { amount: 200 },
    },
    SpaceDef {
        index: 5,
        name: "Northbound Station",
        kind: SpaceKind::Transit { price: 200 },
    },
    street(
        6,
        "Lantern Row",
        ColorGroup::LightBlue,
        100,
        [6, 30, 90, 270, 400, 550],
    ),
    SpaceDef {
        index: 7,
        name: "Chance",
        kind: SpaceKind::CardDraw(DeckKind::Chance),
    },
    street(
        8,
        "Canal Walk",
        ColorGroup::LightBlue,
        100,
        [6, 30, 90, 270, 400, 550],
    ),
    street(
        9,
        "Harbor Terrace",
        ColorGroup::LightBlue,
        120,
        [8, 40, 100, 300, 450, 600],
    ),
    SpaceDef {
        index: 10,
        name: "Jail / Just Visiting",
        kind: SpaceKind::Jail,
    },
    street(
        11,
        "Rosewood Square",
        ColorGroup::Pink,
        140,
        [10, 50, 150, 450, 625, 750],
    ),
    SpaceDef {
        index: 12,
        name: "Municipal Electric",
        kind: SpaceKind::Utility { price: 150 },
    },
    street(
        13,
        "Copperfield Way",
        ColorGroup::Pink,
        140,
        [10, 50, 150, 450, 625, 750],
    ),
    street(
        14,
        "Verbena Crescent",
        ColorGroup::Pink,
        160,
        [12, 60, 180, 500, 700, 900],
    ),
    SpaceDef {
        index: 15,
        name: "Eastgate Terminal",
        kind: SpaceKind::Transit { price: 200 },
    },
    street(
        16,
        "Amberwood Street",
        ColorGroup::Orange,
        180,
        [14, 70, 200, 550, 750, 950],
    ),
    SpaceDef {
        index: 17,
        name: "Community Chest",
        kind: SpaceKind::CardDraw(DeckKind::CommunityChest),
    },
    street(
        18,
        "Clocktower Avenue",
        ColorGroup::Orange,
        180,
        [14, 70, 200, 550, 750, 950],
    ),
    street(
        19,
        "Market Plaza",
        ColorGroup::Orange,
        200,
        [16, 80, 220, 600, 800, 1000],
    ),
    SpaceDef {
        index: 20,
        name: "Free Parking",
        kind: SpaceKind::FreeParking,
    },
    street(
        21,
        "Crimson Boulevard",
        ColorGroup::Red,
        220,
        [18, 90, 250, 700, 875, 1050],
    ),
    SpaceDef {
        index: 22,
        name: "Chance",
        kind: SpaceKind::CardDraw(DeckKind::Chance),
    },
    street(
        23,
        "Beacon Hill",
        ColorGroup::Red,
        220,
        [18, 90, 250, 700, 875, 1050],
    ),
    street(
        24,
        "Grand Pier Road",
        ColorGroup::Red,
        240,
        [20, 100, 300, 750, 925, 1100],
    ),
    SpaceDef {
        index: 25,
        name: "Southbound Station",
        kind: SpaceKind::Transit { price: 200 },
    },
    street(
        26,
        "Saffron Promenade",
        ColorGroup::Yellow,
        260,
        [22, 110, 330, 800, 975, 1150],
    ),
    street(
        27,
        "Sunlit Arcade",
        ColorGroup::Yellow,
        260,
        [22, 110, 330, 800, 975, 1150],
    ),
    SpaceDef {
        index: 28,
        name: "City Waterworks",
        kind: SpaceKind::Utility { price: 150 },
    },
    street(
        29,
        "Gilded Mile",
        ColorGroup::Yellow,
        280,
        [24, 120, 360, 850, 1025, 1200],
    ),
    SpaceDef {
        index: 30,
        name: "Go to Jail",
        kind: SpaceKind::GoToJail,
    },
    street(
        31,
        "Emerald Gardens",
        ColorGroup::Green,
        300,
        [26, 130, 390, 900, 1100, 1275],
    ),
    street(
        32,
        "Cedar Heights",
        ColorGroup::Green,
        300,
        [26, 130, 390, 900, 1100, 1275],
    ),
    SpaceDef {
        index: 33,
        name: "Community Chest",
        kind: SpaceKind::CardDraw(DeckKind::CommunityChest),
    },
    street(
        34,
        "Botanical Crescent",
        ColorGroup::Green,
        320,
        [28, 150, 450, 1000, 1200, 1400],
    ),
    SpaceDef {
        index: 35,
        name: "Westline Depot",
        kind: SpaceKind::Transit { price: 200 },
    },
    SpaceDef {
        index: 36,
        name: "Chance",
        kind: SpaceKind::CardDraw(DeckKind::Chance),
    },
    street(
        37,
        "Sapphire Point",
        ColorGroup::DarkBlue,
        350,
        [35, 175, 500, 1100, 1300, 1500],
    ),
    SpaceDef {
        index: 38,
        name: "Luxury Assessment",
        kind: SpaceKind::Tax { amount: 100 },
    },
    street(
        39,
        "Capital Street",
        ColorGroup::DarkBlue,
        400,
        [50, 200, 600, 1400, 1700, 2000],
    ),
];

/// Returns the nearest transit station index clockwise from `from`.
pub fn nearest_transit(from: usize) -> usize {
    for &idx in &TRANSIT_SPACES {
        if idx > from {
            return idx;
        }
    }
    TRANSIT_SPACES[0]
}

/// Returns the nearest utility space index clockwise from `from`.
pub fn nearest_utility(from: usize) -> usize {
    for &idx in &UTILITY_SPACES {
        if idx > from {
            return idx;
        }
    }
    UTILITY_SPACES[0]
}
