//! Globle: find the mystery country. Each guess shows how far its capital is from the mystery
//! capital, which way to go and a warmer colour when closer. A step game: a country found (or the
//! guesses used up, or a give-up) ends its round and its answer shows off the clock until `next`
//! (`waits` says how much of that reading has gone by); the game's clock ends the game. The same
//! rules as La Promo's `apps/api/app/games/globle/game.py` (tests/contract/globle.rs checks them
//! against it), to the rounding of the km and the bearing. Points (a country's share, less for each
//! guess) are the caller's: `result` has the rounds and the guesses each took.
//!
//! `content` is the world's countries, which stay La Promo's: `{countries: [{name, capital, lat,
//! lon, continent, mena, familiar, aka}]}` (Israel is not on the list), the engine picks the
//! mystery countries from the seed, `settings.region`, `familiar_only` and `rounds`; or the day as
//! La Promo's `generate` builds it, `{region, targets: [name], countries}`.

use crate::game::{Game, Moved, Step, playing, refuse, round_half_even};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// The colour bands by km from the mystery capital (0: red-hot ... 7: far, dark blue).
const BANDS: [f64; 8] = [0.0, 700.0, 1500.0, 3000.0, 5000.0, 8000.0, 12000.0, 20000.0];
const LATE_MS: i64 = 1_500; // a guess this late after the clock still counts: the network
const REVEAL_MAX_MS: i64 = 30_000; // the most of an answer's pause taken off the clock in one move
const EARTH_KM: f64 = 6371.0;
const REGIONS: [(&str, &str); 6] = [
    ("world", "the world"),
    ("mena", "the Middle East & North Africa"),
    ("europe", "Europe"),
    ("africa", "Africa"),
    ("asia", "Asia"),
    ("americas", "the Americas"),
];

#[derive(Deserialize)]
#[serde(default)]
pub struct Settings {
    pub region: String,
    /// The mystery countries are well-known ones (guesses: any).
    pub familiar_only: bool,
    pub rounds: usize,
    pub max_guesses: usize,
    pub arrow: bool,
    pub distance: bool,
    /// Misses before a hint; 0: none.
    pub hint_after: usize,
    /// `continent`, `letter` or `both`.
    pub hint_type: String,
    /// The game's clock in seconds.
    pub time_limit_s: i64,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            region: "world".into(),
            familiar_only: true,
            rounds: 3,
            max_guesses: 10,
            arrow: true,
            distance: true,
            hint_after: 3,
            hint_type: "both".into(),
            time_limit_s: 300,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Country {
    pub name: String,
    pub capital: String,
    pub lat: f64,
    pub lon: f64,
    pub continent: String,
    #[serde(default)]
    pub mena: bool,
    #[serde(default = "yes")]
    pub familiar: bool,
    #[serde(default)]
    pub aka: Vec<String>,
}

fn yes() -> bool {
    true
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Puzzle {
    pub region: String,
    pub targets: Vec<String>,
    /// The countries a player may guess: the region's.
    pub countries: Vec<Country>,
    pub max_guesses: usize,
    pub arrow: bool,
    pub distance: bool,
    pub hint_after: usize,
    pub hint_type: String,
    pub time_limit_s: i64,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Round {
    pub name: String,
    /// The guesses it took.
    pub guesses: usize,
    pub found: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct State {
    /// The country being looked for (those before it are over).
    pub round: usize,
    /// This round's guesses, by name.
    pub guesses: Vec<String>,
    /// The clock when this round ended (its answer shows), else null.
    pub over_ms: Option<i64>,
    pub rounds: Vec<Round>,
    pub finished: bool,
}

fn in_region(c: &Country, region: &str) -> bool {
    match region {
        "world" => true,
        "mena" => c.mena,
        "europe" => c.continent == "Europe",
        "africa" => c.continent == "Africa",
        "asia" => c.continent == "Asia",
        "americas" => c.continent == "North America" || c.continent == "South America",
        _ => false,
    }
}

/// Lower case, no accents or punctuation: for matching typed names.
fn norm(text: &str) -> String {
    let mut plain = String::new();
    for c in text.to_lowercase().chars() {
        if c.is_ascii_alphanumeric() {
            plain.push(c);
        } else if c.is_ascii() {
            plain.push(' ');
        } else if ('\u{300}'..='\u{36f}').contains(&c) {
        } else {
            match crate::liftoff::fold(c) {
                "" => plain.push(' '),
                f => plain.push_str(f),
            }
        }
    }
    plain.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn distance_km(a: &Country, b: &Country) -> f64 {
    let rad = |x: f64| x * (std::f64::consts::PI / 180.0);
    let (la1, la2) = (rad(a.lat), rad(b.lat));
    let (dlat, dlon) = (la2 - la1, rad(b.lon - a.lon));
    let (s1, s2) = ((dlat / 2.0).sin(), (dlon / 2.0).sin());
    let h = s1 * s1 + la1.cos() * la2.cos() * s2 * s2;
    2.0 * EARTH_KM * h.sqrt().min(1.0).asin()
}

/// The compass bearing from capital a toward capital b, degrees clockwise from north.
fn bearing(a: &Country, b: &Country) -> f64 {
    let rad = |x: f64| x * (std::f64::consts::PI / 180.0);
    let (la1, la2) = (rad(a.lat), rad(b.lat));
    let dlon = rad(b.lon - a.lon);
    let y = dlon.sin() * la2.cos();
    let x = la1.cos() * la2.sin() - la1.sin() * la2.cos() * dlon.cos();
    (y.atan2(x) * (180.0 / std::f64::consts::PI) + 360.0) % 360.0
}

fn band(km: f64) -> usize {
    BANDS.iter().rposition(|&start| km >= start).unwrap_or(0)
}

impl Puzzle {
    fn by_name(&self, name: &str) -> &Country {
        self.countries
            .iter()
            .find(|c| c.name == name)
            .expect("a country the puzzle holds")
    }

    fn region_name(&self) -> &str {
        REGIONS
            .iter()
            .find(|r| r.0 == self.region)
            .map_or("the world", |r| r.1)
    }

    /// The country a typed name stands for: its name, or another name it goes by.
    fn find(&self, typed: &Value) -> Option<&Country> {
        let text = typed
            .as_str()
            .filter(|t| (1..=80).contains(&t.chars().count()))?;
        let key = norm(text);
        self.countries.iter().find(|c| {
            std::iter::once(&c.name)
                .chain(&c.aka)
                .any(|n| norm(n) == key)
        })
    }

    fn guess_view(&self, target: &Country, name: &str) -> Value {
        let c = self.by_name(name);
        let found = c.name == target.name;
        let km = if found { 0.0 } else { distance_km(c, target) };
        let mut out = json!({"name": name, "found": found, "band": band(km)});
        if self.distance {
            out["km"] = json!(round_half_even(km / 10.0) * 10);
        }
        if self.arrow && !found {
            out["deg"] = json!(round_half_even(bearing(c, target)));
        }
        out
    }

    fn hints(&self, target: &Country, misses: usize) -> Vec<Value> {
        if self.hint_after == 0 || misses < self.hint_after {
            return vec![];
        }
        let continent = json!({"kind": "continent", "text": format!("{}{}", target.continent,
            if target.mena { " (Middle East & North Africa)" } else { "" })});
        let letter =
            json!({"kind": "letter", "text": target.name.chars().next().map(String::from)});
        match self.hint_type.as_str() {
            "continent" => vec![continent],
            "letter" => vec![letter],
            _ if misses >= self.hint_after + 2 => vec![continent, letter],
            _ => vec![continent],
        }
    }

    /// The game as the player sees it (every move's answer): never a country not over.
    fn played(&self, s: &State) -> Value {
        let n = self.targets.len();
        let results: Vec<Value> = s
            .rounds
            .iter()
            .map(|d| {
                json!({"name": d.name, "guesses": d.guesses, "found": d.found,
                       "capital": self.by_name(&d.name).capital})
            })
            .collect();
        let (mut guesses, mut hints) = (vec![], vec![]);
        if s.round < n {
            let target = self.by_name(&self.targets[s.round]);
            guesses = s
                .guesses
                .iter()
                .map(|g| self.guess_view(target, g))
                .collect();
            let misses = s.guesses.iter().filter(|g| **g != target.name).count();
            hints = self.hints(target, misses);
        }
        json!({"rounds": n, "round": s.round.min(n - 1), "region": self.region_name(),
               "max_guesses": self.max_guesses, "results": results,
               "round_over": s.over_ms.is_some() || s.finished, "finished": s.finished,
               "guesses": guesses, "hints": hints})
    }
}

/// How long the answer of the round just over has been on screen (off the clock, up to
/// `REVEAL_MAX_MS`); 0 while a country is being looked for.
fn reading_ms(s: &State, elapsed_ms: i64) -> i64 {
    s.over_ms
        .map_or(0, |over| (elapsed_ms - over).clamp(0, REVEAL_MAX_MS))
}

pub struct Globle;

impl Game for Globle {
    type Settings = Settings;
    type Puzzle = Puzzle;
    type State = State;

    const HAS_WAITS: bool = true;

    /// The answer on screen being read: off the clock while it shows, up to the cap.
    fn waits(_p: &Puzzle, s: &State, elapsed_ms: i64) -> i64 {
        reading_ms(s, elapsed_ms)
    }

    fn make(seed: u64, s: &Settings, content: &Value) -> Result<Puzzle, String> {
        if !REGIONS.iter().any(|r| r.0 == s.region)
            || !(1..=5).contains(&s.rounds)
            || !(3..=20).contains(&s.max_guesses)
            || !(10..=900).contains(&s.time_limit_s)
            || s.hint_after > 10
            || !["continent", "letter", "both"].contains(&s.hint_type.as_str())
        {
            return Err("region, rounds 1 to 5, max_guesses 3 to 20, time_limit_s 10 to 900, hint_after 0 to 10, hint_type continent, letter or both".into());
        }
        let all: Vec<Country> = serde_json::from_value(content["countries"].clone())
            .map_err(|e| format!("bad `content.countries`: {e}"))?;
        let region = content["region"].as_str().unwrap_or(&s.region).to_string();
        let pool: Vec<Country> = all
            .iter()
            .filter(|c| in_region(c, &region))
            .cloned()
            .collect();
        let targets: Vec<String> = match content.get("targets") {
            Some(t) => serde_json::from_value(t.clone())
                .map_err(|e| format!("bad `content.targets`: {e}"))?,
            None => {
                let mut names: Vec<&String> = pool
                    .iter()
                    .filter(|c| c.familiar || !s.familiar_only)
                    .map(|c| &c.name)
                    .collect();
                names.sort();
                if names.len() < s.rounds {
                    return Err("the region has fewer countries than the rounds".into());
                }
                Rng::new(seed)
                    .sample(&names, s.rounds)
                    .into_iter()
                    .cloned()
                    .collect()
            }
        };
        let p = Puzzle {
            region,
            targets,
            countries: pool,
            max_guesses: s.max_guesses,
            arrow: s.arrow,
            distance: s.distance,
            hint_after: s.hint_after,
            hint_type: s.hint_type.clone(),
            time_limit_s: s.time_limit_s,
        };
        if Self::fits(&p, None) {
            Ok(p)
        } else {
            Err("bad `content`: every target is a country of the region".into())
        }
    }

    fn fits(p: &Puzzle, state: Option<&State>) -> bool {
        let known = |n: &String| p.countries.iter().any(|c| c.name == *n);
        REGIONS.iter().any(|r| r.0 == p.region)
            && !p.targets.is_empty()
            && p.targets.iter().all(known)
            && p.max_guesses > 0
            && state.is_none_or(|s| {
                s.rounds.len() <= p.targets.len()
                    && (s.finished || s.round < p.targets.len())
                    && s.round <= p.targets.len()
                    && s.guesses.iter().all(known)
                    && s.rounds.iter().all(|r| known(&r.name))
            })
    }

    fn start(_p: &Puzzle) -> State {
        State {
            round: 0,
            guesses: vec![],
            over_ms: None,
            rounds: vec![],
            finished: false,
        }
    }

    /// The game, and the names the player may type (with the other names they go by).
    fn view(p: &Puzzle, s: &State) -> Value {
        let mut out = p.played(s);
        out["countries"] = json!(
            p.countries
                .iter()
                .map(|c| json!({"name": c.name, "aka": c.aka}))
                .collect::<Vec<_>>()
        );
        out
    }

    /// `{round, guess: name}` or `{round, give_up: true}` for the country being looked for;
    /// `{type: "next"}` once its answer shows (its reading is the move's `pause_ms`). A move after
    /// the game's clock and 1.5 s (less the answer's reading, for `next`) ends the game
    /// (`time_up`).
    fn step(
        p: &Puzzle,
        s: &State,
        mv: &Value,
        elapsed_ms: i64,
        _args: &Value,
    ) -> Option<Moved<State>> {
        Some(play(p, s, mv, elapsed_ms))
    }

    fn result(p: &Puzzle, s: &State) -> Value {
        json!({"found": s.rounds.iter().filter(|r| r.found).count(), "rounds_over": s.rounds.len(),
               "countries": p.targets.len(), "rounds": s.rounds})
    }

    /// Every country of the day: its capital, and how the player did (null: not reached).
    fn reveal(p: &Puzzle, s: &State) -> Value {
        let countries: Vec<Value> = p
            .targets
            .iter()
            .enumerate()
            .map(|(i, name)| {
                let d = s.rounds.get(i);
                json!({"name": name, "capital": p.by_name(name).capital,
                       "found": d.map(|d| d.found), "guesses": d.map(|d| d.guesses)})
            })
            .collect();
        json!({"countries": countries})
    }

    /// Globle has nothing to check a day against: the day is made from the seed.
    fn issues(_p: &Puzzle, _args: &Value) -> Option<Vec<Value>> {
        Some(vec![])
    }
}

fn end_round(
    p: &Puzzle,
    s: &State,
    guesses: Vec<String>,
    found: bool,
    elapsed_ms: i64,
) -> Moved<State> {
    let entry = Round {
        name: p.targets[s.round].clone(),
        guesses: guesses.len(),
        found,
    };
    let last = s.round + 1 >= p.targets.len();
    let mut rounds = s.rounds.clone();
    rounds.push(entry);
    let new = State {
        round: s.round,
        guesses,
        over_ms: (!last).then_some(elapsed_ms),
        rounds,
        finished: last,
    };
    Ok(Step {
        answer: p.played(&new),
        finished: last,
        state: new,
        pause_ms: 0,
    })
}

fn play(p: &Puzzle, s: &State, mv: &Value, elapsed_ms: i64) -> Moved<State> {
    playing(s.finished)?;
    let going_on = mv.get("type").and_then(Value::as_str) == Some("next");
    // The time reading an answer is off the clock: a "next" is late by the clock without it.
    let clock = elapsed_ms
        - if going_on {
            reading_ms(s, elapsed_ms)
        } else {
            0
        };
    if clock > p.time_limit_s * 1000 + LATE_MS {
        let over = State {
            finished: true,
            ..s.clone()
        };
        let mut said = p.played(&over);
        said["time_up"] = json!(true);
        return Ok(Step {
            state: over,
            answer: said,
            finished: true,
            pause_ms: 0,
        });
    }
    if going_on {
        if s.over_ms.is_none() {
            return Err(refuse("round_not_over", "Find the country first."));
        }
        let pause = reading_ms(s, elapsed_ms);
        let new = State {
            round: s.round + 1,
            guesses: vec![],
            over_ms: None,
            ..s.clone()
        };
        return Ok(Step {
            answer: p.played(&new),
            state: new,
            finished: false,
            pause_ms: pause,
        });
    }
    if s.over_ms.is_some() {
        return Err(refuse("round_over", "Go on to the next country first."));
    }
    if mv.get("round") != Some(&json!(s.round)) {
        return Err(refuse(
            "wrong_round",
            "That isn't the country being looked for.",
        ));
    }
    let target = p.by_name(&p.targets[s.round]);
    let mut guesses = s.guesses.clone();
    if mv.get("give_up") == Some(&json!(true)) {
        return end_round(p, s, guesses, false, elapsed_ms);
    }
    let Some(country) = mv.get("guess").and_then(|g| p.find(g)) else {
        return Err(refuse(
            "unknown_country",
            format!("Not a country in {}.", p.region_name()),
        ));
    };
    if guesses.contains(&country.name) {
        return Err(refuse(
            "already_guessed",
            format!("Already guessed {}.", country.name),
        ));
    }
    guesses.push(country.name.clone());
    let hit = country.name == target.name;
    if hit || guesses.len() >= p.max_guesses {
        return end_round(p, s, guesses, hit, elapsed_ms);
    }
    let new = State {
        guesses,
        ..s.clone()
    };
    Ok(Step {
        answer: p.played(&new),
        state: new,
        finished: false,
        pause_ms: 0,
    })
}
