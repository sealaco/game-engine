//! Bubble Shooter's levels: each a picture of bubbles to clear in the shots given. A picture is rows of letters (spaces only
//! line them up: a short row is drawn half a place in); the first row is a full one of ten places, the next a short one of nine:
//! `.` nothing, `r y g b v k` a bubble of that colour (red, yellow, green, blue, violet, pink), the same in capitals frozen, `#` a
//! stone, `*` a bomb, `@` a rainbow bubble, `c` a chick. All hang from the first row; a stone never sits in it.
//! `stars` is the most shots used for three stars and for two. Every level is cleared by the computer's play (`tests/bubbles_levels.rs`).

pub struct Level {
    pub rows: &'static [&'static str],
    pub shots: i64,
    pub stars: [i64; 2],
}

pub const LEVELS: &[Level] = &[
    // 1 Heart
    Level {
        rows: &[
            "r r k k y y r r k k",
            " r r k k y k r r k",
            "k y r y r r k r k k",
            " . k r r r r k k .",
            ". . r r r r y r . .",
            " . . . r k y . . .",
            ". . . . k k . . . .",
            " . . . . k . . . .",
        ],
        shots: 13,
        stars: [7, 9],
    },
    // 2 Fish
    Level {
        rows: &[
            "y y b b g g y y b b",
            " . b y g g y y b .",
            "b y g g b g b b y g",
            " b b g b b g y b b",
            "b . b g b b b y g .",
            " . . b b b g y . .",
            ". . . b g b y . . .",
        ],
        shots: 14,
        stars: [8, 10],
    },
    // 3 Tree
    Level {
        rows: &[
            "r r y y g g r r y y",
            " . g g r r r y g .",
            ". . y g y r g y . .",
            " r y y y y y g y g",
            "r y y g r y g y r r",
            " . y y g r y g g .",
            ". . y r g y g r . .",
            " . . . y y y . . .",
            ". . . . y y . . . .",
            " . . . . y . . . .",
        ],
        shots: 20,
        stars: [13, 15],
    },
    // 4 Butterfly
    Level {
        rows: &[
            "k k b b y y r r k k",
            " k b b b r y k k b",
            "r r r y r y y y y r",
            " r r k k k b y k r",
            "y y y r . . y y b y",
            " k b b . . . y y y",
            "k k . . . . . . y y",
            " k . . . . . . . b",
        ],
        shots: 16,
        stars: [10, 12],
    },
    // 5 Window
    Level {
        rows: &[
            "k k b b y y r r k k",
            " y k y y y b y r b",
            "y y y k y y k k k k",
            " b b k r r k k b b",
            "y . . . . . . . . k",
            " b . . . . . . . k",
            "k k b b . . k r r y",
        ],
        shots: 20,
        stars: [13, 15],
    },
    // 6 Castle
    Level {
        rows: &[
            "y . r . k k . b . y",
            " r r r r k b y y y",
            "r b b k k k y y y r",
            " y b k k b b b y r",
            "y k k . . . . b y y",
            " k k y . . . k b y",
            "k y r k . . y r r r",
        ],
        shots: 26,
        stars: [17, 20],
    },
    // 7 Ice cream
    Level {
        rows: &[
            "k k b b y y r r k k",
            " k k b y k y y r r",
            ". r y y b b y y k .",
            " . b r r b k b y .",
            ". . y k r r b y . .",
            " . . b r r y b . .",
            ". . . k b y r . . .",
            " . . . k b k . . .",
            ". . . . y k . . . .",
            " . . . . r . . . .",
        ],
        shots: 44,
        stars: [28, 33],
    },
    // 8 Gate
    Level {
        rows: &[
            "k k b b y y r r k k",
            " k b b y r r b k y",
            "k k b r y r k y r y",
            " k y r r k r b k r",
            "y y y r k k r b b b",
            " y r r b b r r b b",
            "# # # . . . . # # #",
            " # # # . . . # # #",
        ],
        shots: 24,
        stars: [15, 18],
    },
    // 9 Snowman
    Level {
        rows: &[
            "r r k k b b y y r r",
            " . k k b y k y b .",
            ". . r # y y # k . .",
            " . . r y y y k . .",
            ". . . k k b r . . .",
            " . b k r r y y r .",
            ". k k r r r b r r .",
            " k r r r # b y r k",
            ". k y y y y k r r .",
            " . y b r # y y k .",
        ],
        shots: 30,
        stars: [19, 23],
    },
    // 10 Mushroom
    Level {
        rows: &[
            "b b y y r r k k b b",
            " b k b b r r b b k",
            "y b r b b b b b b b",
            " y y b b r r b b b",
            ". . # # # # # # . .",
            " . . . r r y . . .",
            ". . . . r r . . . .",
            " . . . . r . . . .",
        ],
        shots: 34,
        stars: [22, 26],
    },
    // 11 Key
    Level {
        rows: &[
            "r r k k b b y y r r",
            " . k k B . . B y r",
            ". . k r . . r r . .",
            " . . r B k B b . .",
            ". . . k b r b . . .",
            " . . . . b K . . .",
            ". . . . b b . . . .",
            " . . . B r b . . .",
            ". . . . r r k . . .",
        ],
        shots: 18,
        stars: [12, 14],
    },
    // 12 Ice castle
    Level {
        rows: &[
            "b . y . v v . r . k",
            " v Y y y y k k B k",
            "v k # k V Y k # k b",
            " r Y y k v v b R r",
            "y r y . r v . r r b",
            " . r r . . . r k .",
        ],
        shots: 36,
        stars: [23, 27],
    },
    // 13 Moon
    Level {
        rows: &[
            "r r k k b b y B . .",
            " r r k b b y Y . .",
            "r k b y b B . . . .",
            " k y k r Y . . . .",
            "r r r R . . . . . .",
            " r r k B . . . . .",
            "k r r k B . . . . .",
            " b r r k k K . . .",
            "y b r k k r K . . .",
        ],
        shots: 44,
        stars: [28, 33],
    },
    // 14 Owl
    Level {
        rows: &[
            "k k b b y y g g r r",
            " k k b y r b b k r",
            "g y B y y b b K g r",
            " y y y y * k g k g",
            "y k y k b g y y r g",
            " . k g k y b g g .",
            ". . * g g b g * . .",
            " . . . g g b . . .",
        ],
        shots: 20,
        stars: [13, 15],
    },
    // 15 Cherries
    Level {
        rows: &[
            "k k b b y y r r k k",
            " k k b r k r r y k",
            "r y y k k y r r k k",
            " . y r b . r y y .",
            ". k b b . . y b y .",
            " . r * b . y * y .",
            ". . r r . . y k . .",
        ],
        shots: 24,
        stars: [15, 18],
    },
    // 16 Balloon
    Level {
        rows: &[
            "g g r r k k b b y y",
            " b g k g k g g r r",
            "r k k r k k y k k y",
            " . y y r r r k y .",
            ". . r k k g k k . .",
            " . . b y * k k . .",
            ". . . r y r g . . .",
            " . . . g . b . . .",
            ". . . * r k * . . .",
        ],
        shots: 42,
        stars: [27, 32],
    },
    // 17 Rainbow
    Level {
        rows: &[
            "y y g g r r k k b b",
            " . y k @ b @ k k .",
            "y b g b b b k k b k",
            " y b g . . . b k b",
            "r y @ y . . b @ k b",
            " k b y . . . r y r",
            "k b k . . . . g k k",
            " y k . . . . . b y",
            "y y . . . . . . k g",
        ],
        shots: 22,
        stars: [14, 17],
    },
    // 18 Umbrella
    Level {
        rows: &[
            "r r k k b b y y g g",
            " . y k b b b r k .",
            "g r @ k k r b @ k k",
            " g y k k k r b b k",
            "y y @ y k r k @ r k",
            " y . k y . k k . r",
            ". . . . y . . . . .",
            " . . . . k . . . .",
            ". . . . r r . . . .",
        ],
        shots: 22,
        stars: [14, 17],
    },
    // 19 Jellyfish
    Level {
        rows: &[
            "r r k k b b y y g g",
            " r y b k b y b b k",
            "g g @ b y y k @ y y",
            " g g g r g g k g y",
            "g b g g g g r r b y",
            " b . b . g . g . y",
            "r . y . g g . g . r",
            " r . b . . . g . b",
            "r . . * . . * . . k",
        ],
        shots: 30,
        stars: [19, 23],
    },
    // 20 Pond
    Level {
        rows: &[
            "r r k k b b y y g g",
            " y b r r r b g y b",
            "r r y r r b g g g b",
            " r r y y r b b y k",
            "r y r c b y c b k y",
            " y y k k y y y b b",
            "b y k g g y y r b b",
            " y g r b c k r k b",
            ". y y g b g g b b .",
            " . . r b b g k . .",
        ],
        shots: 13,
        stars: [7, 9],
    },
    // 21 Henhouse
    Level {
        rows: &[
            "r r k k b b y y r r",
            " b k k k b b y b b",
            "y b y y y k k y k b",
            " b k r k k k k b y",
            "y r c k k b k c y b",
            " r k y y y b y k r",
            "b y r k k r r k r k",
            " . y k k k y k b .",
            ". . k y b r r k . .",
        ],
        shots: 15,
        stars: [9, 11],
    },
    // 22 Farm
    Level {
        rows: &[
            "g g r r k k b b y y",
            " r Y r c g c b K y",
            "r g b * k y * r y r",
            " y Y k k b g g Y r",
            "g y c g g b b c y k",
            " b y g b r r r k r",
            "b y k # g k # r y k",
            " . k k c k c k k .",
            ". . k g g g g k . .",
            " . . . r g b . . .",
        ],
        shots: 16,
        stars: [10, 12],
    },
    // 23 Nest
    Level {
        rows: &[
            "y y r r k k b b y y",
            " y r c r y b c b y",
            "b k b b y y r b y y",
            " b r y k y k b r b",
            ". b y k r y k r b .",
            " . y k r r r y y .",
            ". . y r r r y y . .",
            " . . . r b r . . .",
        ],
        shots: 30,
        stars: [19, 23],
    },
    // 24 Barn
    Level {
        rows: &[
            "k k b b y y g g r r",
            " k c b y y y b c k",
            "y k y k r k y k y y",
            " # # # . . . # # #",
            "k k r r r r r r r r",
            " . b y r r r k r .",
            ". . k g r r r r . .",
        ],
        shots: 54,
        stars: [34, 41],
    },
    // 25 Shield
    Level {
        rows: &[
            "y y g g v v r r k k",
            " r R v r v v b K k",
            "r g # r b r g # r r",
            " b k g * k * k g g",
            "b k r r r g k g g g",
            " . r v G r k G v .",
            ". . g v b r r r . .",
            " . . . r r y . . .",
            ". . . . k v . . . .",
            " . . . . b . . . .",
        ],
        shots: 36,
        stars: [23, 27],
    },
    // 26 Whale
    Level {
        rows: &[
            "b b y y g g v v r r",
            " b R b y b r v R v",
            "r # c v v v b c # y",
            " r g Y y v v R v v",
            "r r # k y k b # v v",
            " . k b k c b g k .",
            ". . r k v g v r . .",
            " . . . k b b . . .",
            ". . . . * * . . . .",
        ],
        shots: 36,
        stars: [23, 27],
    },
    // 27 Peacock
    Level {
        rows: &[
            "g g v v r r k k b b",
            " b g b v r r k k k",
            "k @ k b k k r g @ v",
            " b b B k y r Y g v",
            "k r r b * * v k v v",
            " v k # g g v # v b",
            ". g r b b k b g g .",
            " . . r r v y b . .",
            ". . . k y k v . . .",
            " . . . . y . . . .",
        ],
        shots: 45,
        stars: [27, 32],
    },
    // 28 Pirate ship
    Level {
        rows: &[
            "g g v v r r k k b b",
            " y @ g v g b y @ k",
            "y y V # b y # Y k v",
            " y b * r g g * g b",
            "v b g g v y g v r b",
            " . b v B y Y y k .",
            ". . g r k r k k . .",
            " . . y r # v k . .",
            ". . . . k v . . . .",
            " . . . . b . . . .",
        ],
        shots: 58,
        stars: [37, 44],
    },
    // 29 Castle II
    Level {
        rows: &[
            "g g v v r r k k b b",
            " g Y v r v b b K v",
            "y b y b @ @ b k k y",
            " k # r k b b g # y",
            "k y g b b b b g g g",
            " v G * y y r * Y k",
            "b r k # b g # r y k",
            " . r k r k y r r .",
            ". . k v g b r r . .",
            " . . . v v b . . .",
        ],
        shots: 60,
        stars: [38, 45],
    },
    // 30 Dragon
    Level {
        rows: &[
            "r r k k b b y y g g",
            " g K y @ k @ y R k",
            "b b # g r v k # r y",
            " y * g G g G b * y",
            "g y g # k g # b b g",
            " b R y b r v v B y",
            "r k * b b v y * g g",
            " . b # v g y # g .",
            ". . b V g b Y r . .",
            " . . g k k k y . .",
        ],
        shots: 62,
        stars: [39, 47],
    },
];
