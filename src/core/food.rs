//! The eight pickups, their weighted roll and placement.
//!
//! Points and weights are the C++ `kFoodDefinitions` table, in the same
//! order. Only the names changed for the mosaic theme:
//! Apple→Egg, Gem→Fig, Star→Grapes, Ring→Pomegranate, Bolt→Fish,
//! Plus→Amphora, Coin→Aureus, Crown→Laurel.

use super::grid::{Pos, HEIGHT, WIDTH};
use super::rng::Rng;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FoodKind {
    Egg,
    Fig,
    Grapes,
    Pomegranate,
    Fish,
    Amphora,
    Aureus,
    Laurel,
}

pub struct FoodDef {
    pub kind: FoodKind,
    pub name: &'static str,
    pub points: u32,
    /// Out of [`TOTAL_WEIGHT`]; the weights read as percentages.
    pub weight: u32,
}

pub const FOODS: [FoodDef; 8] = [
    FoodDef {
        kind: FoodKind::Egg,
        name: "Egg",
        points: 1,
        weight: 28,
    },
    FoodDef {
        kind: FoodKind::Fig,
        name: "Fig",
        points: 3,
        weight: 20,
    },
    FoodDef {
        kind: FoodKind::Grapes,
        name: "Grapes",
        points: 5,
        weight: 16,
    },
    FoodDef {
        kind: FoodKind::Pomegranate,
        name: "Pomegranate",
        points: 7,
        weight: 12,
    },
    FoodDef {
        kind: FoodKind::Fish,
        name: "Fish",
        points: 9,
        weight: 9,
    },
    FoodDef {
        kind: FoodKind::Amphora,
        name: "Amphora",
        points: 11,
        weight: 7,
    },
    FoodDef {
        kind: FoodKind::Aureus,
        name: "Aureus",
        points: 13,
        weight: 5,
    },
    FoodDef {
        kind: FoodKind::Laurel,
        name: "Laurel wreath",
        points: 15,
        weight: 3,
    },
];

pub const TOTAL_WEIGHT: u32 = {
    let mut sum = 0;
    let mut i = 0;
    while i < FOODS.len() {
        sum += FOODS[i].weight;
        i += 1;
    }
    sum
};

impl FoodKind {
    pub const ALL: [FoodKind; 8] = [
        FoodKind::Egg,
        FoodKind::Fig,
        FoodKind::Grapes,
        FoodKind::Pomegranate,
        FoodKind::Fish,
        FoodKind::Amphora,
        FoodKind::Aureus,
        FoodKind::Laurel,
    ];

    pub fn def(self) -> &'static FoodDef {
        &FOODS[self.index()]
    }

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn points(self) -> u32 {
        self.def().points
    }

    pub fn name(self) -> &'static str {
        self.def().name
    }
}

/// Map a roll in `1..=TOTAL_WEIGHT` to a kind: subtract each weight in table
/// order and take the first that brings the roll to zero or below (C++
/// `rollFoodType()`).
pub fn kind_for_roll(roll: u32) -> FoodKind {
    let mut left = i64::from(roll);
    for def in &FOODS {
        left -= i64::from(def.weight);
        if left <= 0 {
            return def.kind;
        }
    }
    FoodKind::Egg
}

pub fn roll_kind(rng: &mut Rng) -> FoodKind {
    kind_for_roll(rng.range_inclusive(1, TOTAL_WEIGHT))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Food {
    pub pos: Pos,
    pub kind: FoodKind,
}

/// Place a new pickup on a uniformly chosen free interior cell, or return
/// `None` if every interior cell is taken.
///
/// The C++ redraws random cells until one is free, which never ends on a
/// full floor. Choosing from the free cells keeps the same distribution and
/// always finishes.
pub fn place(rng: &mut Rng, occupied: impl Fn(Pos) -> bool) -> Option<Food> {
    let free: Vec<Pos> = (1..HEIGHT - 1)
        .flat_map(|y| (1..WIDTH - 1).map(move |x| Pos::new(x, y)))
        .filter(|&p| !occupied(p))
        .collect();
    if free.is_empty() {
        return None;
    }
    let pos = free[rng.below(free.len() as u32) as usize];
    Some(Food {
        pos,
        kind: roll_kind(rng),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weights_sum_to_100() {
        assert_eq!(TOTAL_WEIGHT, 100);
    }

    #[test]
    fn table_is_in_kind_order_with_cpp_points() {
        let points: Vec<u32> = FOODS.iter().map(|d| d.points).collect();
        assert_eq!(points, [1, 3, 5, 7, 9, 11, 13, 15]);
        for (i, kind) in FoodKind::ALL.iter().enumerate() {
            assert_eq!(kind.index(), i);
            assert_eq!(FOODS[i].kind, *kind);
        }
    }

    #[test]
    fn roll_boundaries_pick_each_kind() {
        use FoodKind::*;
        let edges = [
            (1, Egg),
            (28, Egg),
            (29, Fig),
            (48, Fig),
            (49, Grapes),
            (64, Grapes),
            (65, Pomegranate),
            (76, Pomegranate),
            (77, Fish),
            (85, Fish),
            (86, Amphora),
            (92, Amphora),
            (93, Aureus),
            (97, Aureus),
            (98, Laurel),
            (100, Laurel),
        ];
        for (roll, kind) in edges {
            assert_eq!(kind_for_roll(roll), kind, "roll {roll}");
        }
    }

    #[test]
    fn food_never_on_snake_or_frame() {
        let mut rng = Rng::new(99);
        let snake = [Pos::new(8, 10), Pos::new(7, 10), Pos::new(6, 10)];
        for _ in 0..5_000 {
            let food = place(&mut rng, |p| snake.contains(&p)).unwrap();
            assert!(!food.pos.is_frame(), "{:?}", food.pos);
            assert!(!snake.contains(&food.pos));
        }
    }

    #[test]
    fn last_free_cell_is_found_and_a_full_floor_gives_none() {
        let mut rng = Rng::new(3);
        let last = Pos::new(31, 17);
        let food = place(&mut rng, |p| p != last).unwrap();
        assert_eq!(food.pos, last);
        assert!(place(&mut rng, |_| true).is_none());
    }
}
