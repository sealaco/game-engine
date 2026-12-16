//! Pin It: places of Lebanon named one by one; tap where each is on a blank map. A step game: each
//! place has its own clock from when it is served, a tap is judged by its distance, and the right
//! spot (and a fact) shows off the clock until `next`; the hint names the place's governorate. The
//! same rules as La Promo's `apps/api/app/games/pin_it/game.py` (tests/contract/pin_it.rs checks
//! them against it). Points (the distance's and the speed bonus, each times the distance's share)
//! are the caller's; a tap's `result` (`right`, `close` or `far`) and its `km` are La Promo's.
//!
//! `content` is the day as La Promo's `generate` builds it: `{places: [{place_id, slug, place,
//! governorate, kind, level, lat, lng, fact, checked}], levels, relaxed, source}`. Which places
//! play on which day stays with the caller.

use crate::arith::Frac;
use crate::game::{Game, HintKind, HintKinds, Moved, Refused, refuse};
use crate::quiz::{self, ITEM_GRACE_MS, REVEAL_MAX_MS, Run};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// Lebanon's 8 governorates, by key.
const GOVERNORATES: [(&str, &str); 8] = [
    ("beirut", "Beirut"),
    ("mount_lebanon", "Mount Lebanon"),
    ("north", "North"),
    ("akkar", "Akkar"),
    ("bekaa", "Bekaa"),
    ("baalbek_hermel", "Baalbek-Hermel"),
    ("south", "South"),
    ("nabatieh", "Nabatieh"),
];

#[derive(Deserialize)]
#[serde(default)]
pub struct Settings {
    pub clock_s: i64,
    pub full_km: i64,
    pub zero_km: i64,
    /// Read only to tell a tap that earns something (`close`) from one that doesn't (`far`).
    pub distance_points: i64,
    pub speed_bonus_max: i64,
    pub speed_full_s: i64,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            clock_s: 15,
            full_km: 3,
            zero_km: 40,
            distance_points: 160,
            speed_bonus_max: 40,
            speed_full_s: 3,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Item {
    pub place_id: String,
    #[serde(default)]
    pub slug: String,
    pub place: String,
    pub governorate: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub level: String,
    pub lat: f64,
    pub lng: f64,
    #[serde(default)]
    pub fact: Option<String>,
    #[serde(default)]
    pub checked: bool,
}

#[derive(Deserialize)]
struct Day {
    places: Vec<Item>,
    #[serde(default)]
    relaxed: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Puzzle {
    pub places: Vec<Item>,
    #[serde(default)]
    pub relaxed: Vec<String>,
    pub clock_s: i64,
    pub full_km: i64,
    pub zero_km: i64,
    pub distance_points: i64,
    pub speed_bonus_max: i64,
    pub speed_full_s: i64,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Entry {
    pub index: usize,
    /// `right`, `close`, `far` or `timeout`.
    pub result: String,
    pub tap: Option<[f64; 2]>,
    /// The tap's distance to the place, to a tenth.
    pub km: Option<f64>,
    pub ms: i64,
}

type State = Run<Entry>;

impl Puzzle {
    /// What a tap `tenths` of a km from the place earns at `t_ms`, in points: the distance's
    /// points and the speed bonus, each times the distance's share.
    fn earns(&self, tenths: i64, t_ms: i64) -> i64 {
        let share = quiz::map_share(tenths, self.full_km, self.zero_km);
        if share.n <= 0 {
            return 0;
        }
        let fast = Frac::int(i128::from(self.speed_full_s) * 1000);
        let end = Frac::int(i128::from(self.clock_s) * 1000);
        let bonus = quiz::even_bonus(t_ms, fast, end, self.speed_bonus_max);
        let part = |points: i64| quiz::round_half_up(Frac::int(i128::from(points)).mul(share));
        part(self.distance_points) + part(bonus)
    }
}

fn region_name(key: &str) -> &str {
    GOVERNORATES
        .iter()
        .find(|g| g.0 == key)
        .map_or(key, |g| g.1)
}

fn item_view(p: &Puzzle, s: &State) -> Value {
    let region = s
        .hinted(s.at, "region", "place")
        .map(|h| json!({"governorate": h["governorate"], "name": h["name"]}));
    json!({"index": s.at, "name": p.places[s.at].place, "region": region,
           "shown_ms": s.shown_ms})
}

fn answered_view(p: &Puzzle, e: &Entry) -> Value {
    let item = &p.places[e.index];
    json!({"index": e.index, "result": e.result, "tap": e.tap, "km": e.km, "place": item.place,
           "governorate": item.governorate, "lat": item.lat, "lng": item.lng,
           "fact": item.fact, "ms": e.ms})
}

fn hint_lock(p: &Puzzle, s: &State, elapsed_ms: i64) -> Option<Value> {
    if s.finished || s.revealing {
        return Some(json!({"code": "between_places"}));
    }
    (elapsed_ms - s.shown_ms > p.clock_s * 1000 + ITEM_GRACE_MS).then(|| json!({"code": "time_up"}))
}

pub struct PinIt;

impl Game for PinIt {
    type Settings = Settings;
    type Puzzle = Puzzle;
    type State = State;

    fn make(_seed: u64, s: &Settings, content: &Value) -> Result<Puzzle, String> {
        if !(1..=900).contains(&s.clock_s) || s.full_km < 0 || s.zero_km < 0 {
            return Err("clock_s is 1 to 900; full_km and zero_km are not negative".into());
        }
        let day: Day =
            serde_json::from_value(content.clone()).map_err(|e| format!("bad `content`: {e}"))?;
        let p = Puzzle {
            places: day.places,
            relaxed: day.relaxed,
            clock_s: s.clock_s,
            full_km: s.full_km,
            zero_km: s.zero_km,
            distance_points: s.distance_points,
            speed_bonus_max: s.speed_bonus_max,
            speed_full_s: s.speed_full_s,
        };
        if Self::fits(&p, None) {
            Ok(p)
        } else {
            Err("bad `content.places`: each needs a lat and lng".into())
        }
    }

    fn fits(p: &Puzzle, state: Option<&State>) -> bool {
        !p.places.is_empty()
            && p.clock_s > 0
            && state.is_none_or(|s| {
                s.fits(p.places.len()) && s.answers.iter().all(|e| e.index < p.places.len())
            })
    }

    fn start(_p: &Puzzle) -> State {
        Run::new()
    }

    /// The place on screen (its name, never where it is), the answers so far and the taps right.
    fn view(p: &Puzzle, s: &State) -> Value {
        let finished = s.finished || s.at >= p.places.len();
        json!({"count": p.places.len(), "position": s.at.min(p.places.len()),
               "place": if finished { Value::Null } else { item_view(p, s) },
               "revealing": s.revealing && !finished,
               "answered": s.answers.iter().map(|e| answered_view(p, e)).collect::<Vec<_>>(),
               "right": s.answers.iter().filter(|e| e.result == "right").count(),
               "finished": finished})
    }

    /// `{tap: {lat, lng}}`, or `{tap: null}` once the place's own time is up (`time_left` before
    /// it); `{type: "next"}` ends the reveal, off the clock (`pause_ms`). An answer after the
    /// place's time and 1.5 s is a time out (and the pause is the wait past the time).
    fn step(
        p: &Puzzle,
        s: &State,
        mv: &Value,
        elapsed_ms: i64,
        _args: &Value,
    ) -> Option<Moved<State>> {
        Some(answer(p, s, mv, elapsed_ms))
    }

    fn result(p: &Puzzle, s: &State) -> Value {
        let count = |r: &str| s.answers.iter().filter(|e| e.result == r).count();
        json!({"right": count("right"), "close": count("close"), "far": count("far"),
               "timeouts": count("timeout"), "answered": s.answers.len(),
               "places": p.places.len(), "log": s.answers})
    }

    /// Every place of the day: where it is (with its fact), the player's tap (null: not reached).
    fn reveal(p: &Puzzle, s: &State) -> Value {
        let places: Vec<Value> = p
            .places
            .iter()
            .enumerate()
            .map(|(i, item)| {
                let e = s.answers.iter().find(|e| e.index == i);
                json!({"index": i, "place": item.place, "governorate": item.governorate,
                       "kind": item.kind, "lat": item.lat, "lng": item.lng, "fact": item.fact,
                       "tap": e.and_then(|e| e.tap), "km": e.and_then(|e| e.km),
                       "result": e.map(|e| &e.result)})
            })
            .collect();
        json!({"places": places})
    }

    /// `region`, once a place: the governorate of the place on screen.
    fn hint_kinds(p: &Puzzle, s: &State, elapsed_ms: i64) -> Option<HintKinds> {
        Some(HintKinds {
            current_try: 1,
            lock: hint_lock(p, s, elapsed_ms),
            given: s.hints.len(),
            in_order: false,
            keys: vec![HintKind {
                key: "region",
                unavailable: s
                    .hinted(s.at, "region", "place")
                    .map(|_| json!({"code": "used"})),
            }],
        })
    }

    fn hint(
        p: &Puzzle,
        s: &State,
        key: &str,
        args: &Value,
    ) -> Option<Result<(State, Value), Refused>> {
        Some((|| {
            if key != "region" {
                return Err(refuse("no_hint", "Pin It has no such hint."));
            }
            let elapsed_ms = args.get("elapsed_ms").and_then(Value::as_i64).unwrap_or(0);
            if hint_lock(p, s, elapsed_ms).is_some() {
                return Err(refuse("hint_locked", "Hints are for the place on screen."));
            }
            if s.hinted(s.at, "region", "place").is_some() {
                return Err(refuse("used", "You've had this hint already."));
            }
            let item = &p.places[s.at];
            let hint = json!({"place": s.at, "governorate": item.governorate,
                              "name": region_name(&item.governorate)});
            Ok((s.with_hint("region", &hint), hint))
        })())
    }

    /// The day against the bank as it is now (`content: {places: [{place_id, place,
    /// map_point}]}`, `map_point` whether the place has one): a place removed or without a map
    /// point (bad: build the day again), and what the build gave up (warn, note).
    fn issues(p: &Puzzle, args: &Value) -> Option<Vec<Value>> {
        let mut out = vec![];
        if let Some(now) = args
            .get("content")
            .and_then(|c| c.get("places"))
            .and_then(Value::as_array)
        {
            for item in &p.places {
                match now
                    .iter()
                    .find(|f| quiz::id_text(&f["place_id"]) == item.place_id)
                {
                    None => out.push(quiz::bad(
                        "place_gone",
                        format!(
                            "{} was removed or turned off: build the day again.",
                            item.place
                        ),
                    )),
                    Some(f) if f["map_point"] != json!(true) => {
                        let name = f["place"].as_str().unwrap_or(&item.place);
                        out.push(quiz::bad(
                            "no_map_point",
                            format!("{name} has no map point any more."),
                        ));
                    }
                    Some(_) => {}
                }
            }
        }
        for code in &p.relaxed {
            out.push(match code.as_str() {
                "unchecked" => quiz::info(
                    "relaxed_unchecked",
                    "A map point not checked yet is played: check the bank's map points.",
                ),
                "level" => quiz::warn(
                    "relaxed_level",
                    "The bank is short of places of a level for this day: it plays some of another.",
                ),
                other => quiz::warn(
                    &format!("relaxed_{other}"),
                    "Some places play again within a week: add places to the bank.",
                ),
            });
        }
        Some(out)
    }
}

fn answer(p: &Puzzle, s: &State, mv: &Value, elapsed_ms: i64) -> Moved<State> {
    if let Some(next) = s.start_move(mv, elapsed_ms, "place", "Answer the place first.", |r| {
        item_view(p, r)
    })? {
        return Ok(next);
    }
    let Some(raw) = mv.get("tap") else {
        return Err(refuse("invalid_move", "Tap the map."));
    };
    let tap = if raw.is_null() {
        None
    } else {
        Some(quiz::parse_tap(raw).ok_or_else(|| refuse("invalid_tap", "Tap a point on the map."))?)
    };
    let t = (elapsed_ms - s.shown_ms).max(0);
    let place_ms = p.clock_s * 1000;
    if tap.is_none() {
        quiz::ensure_time_up(t, place_ms)?;
    }
    let late = t > place_ms + ITEM_GRACE_MS;
    let pause = if late {
        (t - place_ms).min(REVEAL_MAX_MS)
    } else {
        0
    };
    let item = &p.places[s.at];
    let mut km = None;
    let result = match tap {
        Some(at) if !late => {
            let tenths = quiz::tenths(quiz::km(at, (item.lat, item.lng)));
            km = Some(tenths as f64 / 10.0);
            if tenths <= p.full_km * 10 {
                "right"
            } else if p.earns(tenths, t) > 0 {
                "close"
            } else {
                "far"
            }
        }
        _ => "timeout",
    };
    let entry = Entry {
        index: s.at,
        result: result.into(),
        tap: tap.filter(|_| !late).map(|(a, b)| [a, b]),
        km,
        ms: t,
    };
    let new = s.answered(entry.clone(), p.places.len(), elapsed_ms, pause, false);
    let mut said = answered_view(p, &entry);
    said["correct"] = json!(result == "right");
    said["finished"] = json!(new.finished);
    Ok(quiz::moved(new, said, pause))
}
