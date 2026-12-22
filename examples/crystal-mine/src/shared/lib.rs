//! The rules of the game, and what the server and the clients tell each other.
//!
//! Nothing here touches Roblox, so `cargo test` runs the tests below.

/// The remote event that sends a player's [`Profile`] after each change.
pub const PROFILE: &str = "Profile";
/// The remote function that takes a [`Request`] and answers with a [`Reply`].
pub const SHOP: &str = "Shop";

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Gem {
    Quartz,
    Ruby,
    Diamond,
}

impl Gem {
    pub fn price(self) -> i64 {
        match self {
            Gem::Quartz => 5,
            Gem::Ruby => 20,
            Gem::Diamond => 100,
        }
    }

    /// How much mining the rock around it takes.
    pub fn hardness(self) -> i32 {
        match self {
            Gem::Quartz => 3,
            Gem::Ruby => 8,
            Gem::Diamond => 20,
        }
    }

    /// The gem for a random number from 0 to 1.
    pub fn from_roll(roll: f64) -> Gem {
        match roll {
            r if r < 0.7 => Gem::Quartz,
            r if r < 0.95 => Gem::Ruby,
            _ => Gem::Diamond,
        }
    }
}

pub struct Pickaxe {
    pub name: &'static str,
    /// How much one click mines.
    pub power: i32,
    pub price: i64,
}

pub const PICKAXES: [Pickaxe; 4] = [
    Pickaxe { name: "Wooden", power: 1, price: 0 },
    Pickaxe { name: "Stone", power: 2, price: 50 },
    Pickaxe { name: "Iron", power: 4, price: 400 },
    Pickaxe { name: "Golden", power: 10, price: 2500 },
];

/// How many gems a player can carry.
pub const BAG: usize = 20;

/// What a player owns. This is also what is saved.
#[derive(Clone, Debug, PartialEq)]
pub struct Profile {
    pub coins: i64,
    /// The best pickaxe, by its place in [`PICKAXES`].
    pub pickaxe: usize,
    pub gems: Vec<Gem>,
}

impl Default for Profile {
    fn default() -> Profile {
        Profile { coins: 0, pickaxe: 0, gems: Vec::new() }
    }
}

impl Profile {
    /// Saved data can be from an older version of the game with more pickaxes.
    pub fn pickaxe(&self) -> &'static Pickaxe {
        PICKAXES.get(self.pickaxe).unwrap_or(&PICKAXES[0])
    }

    pub fn next_pickaxe(&self) -> Option<&'static Pickaxe> {
        PICKAXES.get(self.pickaxe + 1)
    }

    pub fn bag_is_full(&self) -> bool {
        self.gems.len() >= BAG
    }

    /// Sells every gem, and gives what they brought.
    pub fn sell(&mut self) -> i64 {
        let earned = self.gems.drain(..).map(Gem::price).sum();
        self.coins += earned;
        earned
    }

    pub fn upgrade(&mut self) -> Result<&'static Pickaxe, Refusal> {
        let next = self.next_pickaxe().ok_or(Refusal::NothingBetter)?;
        if self.coins < next.price {
            return Err(Refusal::TooExpensive { missing: next.price - self.coins });
        }
        self.coins -= next.price;
        self.pickaxe += 1;
        Ok(next)
    }
}

/// What a player asks the shop for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Request {
    Sell,
    Upgrade,
}

/// The shop's answer.
#[derive(Clone, Debug, PartialEq)]
pub enum Reply {
    Sold { earned: i64 },
    Upgraded { pickaxe: String },
    Refused(Refusal),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Refusal {
    NothingBetter,
    TooExpensive { missing: i64 },
    /// The player's data hasn't loaded yet.
    NotReady,
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Refusal::NothingBetter => write!(f, "You have the best pickaxe"),
            Refusal::TooExpensive { missing } => write!(f, "You need {missing} more coins"),
            Refusal::NotReady => write!(f, "Still loading"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selling_empties_the_bag() {
        let mut profile = Profile { gems: vec![Gem::Quartz, Gem::Ruby, Gem::Quartz], ..Profile::default() };
        assert_eq!(profile.sell(), 30);
        assert_eq!(profile, Profile { coins: 30, ..Profile::default() });
        assert_eq!(profile.sell(), 0);
    }

    #[test]
    fn upgrades_cost_their_price() {
        let mut profile = Profile { coins: 60, ..Profile::default() };
        assert!(profile.upgrade().is_ok_and(|p| p.name == "Stone"));
        assert_eq!(profile.coins, 10);
        assert_eq!(profile.upgrade().err(), Some(Refusal::TooExpensive { missing: 390 }));
        assert_eq!((profile.coins, profile.pickaxe), (10, 1));
    }

    #[test]
    fn the_best_pickaxe_has_no_upgrade() {
        let mut profile = Profile { coins: 1_000_000, pickaxe: PICKAXES.len() - 1, ..Profile::default() };
        assert_eq!(profile.upgrade().err(), Some(Refusal::NothingBetter));
    }

    #[test]
    fn every_roll_gives_a_gem() {
        assert_eq!([0.0, 0.7, 0.95, 1.0].map(Gem::from_roll), [Gem::Quartz, Gem::Ruby, Gem::Diamond, Gem::Diamond]);
    }
}
