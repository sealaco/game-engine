//! Guess the Place: photos of places in Lebanon, one at a time; where is each one? A step game: on
//! a choice day the player picks the place's name, on a map day taps the map (a tap is judged by
//! its distance to the place). Each photo has its own clock (or the whole game one), from when it
//! is on screen (`shown` takes the load off the clock); the answer shows off the clock until
//! `next`. The same rules as La Promo's `apps/api/app/games/guess_place/game.py`
//! (tests/contract/guess_place.rs checks them against it). Points are the caller's; a tap's
//! `result` (`right`, `close` or `far`) and its `km` are La Promo's. A photo's address is the
//! caller's own (`addressed`): the engine's views carry the content's `path` and `host` as they
//! are.
//!
//! `content` is the day as La Promo's `generate` builds it: `{answer: "choice" | "map", decoys,
//! tag, levels, photos: [{photo_id, place_id, slug, path, host, width, height, credit, licence,
//! source_url, place, governorate, kind, level, lat, lng, fact, choices, choice_ids, answer,
//! fifty}], relaxed, source}`. Which photos play on which day stays with the caller.

use crate::arith::Frac;
use crate::game::{Game, HintKind, HintKinds, Moved, Refused, playing, refuse};
use crate::quiz::{self, ITEM_GRACE_MS, REVEAL_MAX_MS, Run};
use crate::rng::Rng;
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
    /// `per` (a clock for each photo) or `all` (one for the whole game).
    pub clock: String,
    pub clock_s: i64,
    pub show_fact: bool,
    /// How a photo shows: `full`, `zoom` or `blur` (`full` has no "whole photo" hint).
    pub reveal: String,
    /// Photos a game (the photo's share of a whole game's clock).
    pub photos: i64,
    /// Read only to tell a tap that earns something (`close`) from one that doesn't (`far`).
    pub points_right: i64,
    pub speed_bonus_max: i64,
    pub speed_full_s: i64,
    pub map_full_km: i64,
    pub map_zero_km: i64,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            clock: "per".into(),
            clock_s: 15,
            show_fact: true,
            reveal: "zoom".into(),
            photos: 5,
            points_right: 120,
            speed_bonus_max: 80,
            speed_full_s: 3,
            map_full_km: 5,
            map_zero_km: 60,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Item {
    pub photo_id: String,
    pub place_id: String,
    #[serde(default)]
    pub slug: String,
    pub path: String,
    pub host: String,
    #[serde(default)]
    pub width: Option<i64>,
    #[serde(default)]
    pub height: Option<i64>,
    #[serde(default)]
    pub credit: String,
    #[serde(default)]
    pub licence: String,
    #[serde(default)]
    pub source_url: Option<String>,
    pub place: String,
    pub governorate: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub level: String,
    #[serde(default)]
    pub lat: Option<f64>,
    #[serde(default)]
    pub lng: Option<f64>,
    #[serde(default)]
    pub fact: Option<String>,
    #[serde(default)]
    pub choices: Vec<String>,
    #[serde(default)]
    pub choice_ids: Vec<String>,
    #[serde(default)]
    pub answer: Option<usize>,
    #[serde(default)]
    pub fifty: Vec<usize>,
}

#[derive(Deserialize)]
struct Day {
    #[serde(default = "choice")]
    answer: String,
    photos: Vec<Item>,
    #[serde(default)]
    relaxed: Vec<String>,
}

fn choice() -> String {
    "choice".into()
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Puzzle {
    /// `choice` or `map`.
    pub answer: String,
    pub photos: Vec<Item>,
    #[serde(default)]
    pub relaxed: Vec<String>,
    pub clock: String,
    pub clock_s: i64,
    pub show_fact: bool,
    pub reveal: String,
    pub game_photos: i64,
    pub points_right: i64,
    pub speed_bonus_max: i64,
    pub speed_full_s: i64,
    pub map_full_km: i64,
    pub map_zero_km: i64,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Entry {
    pub index: usize,
    /// `right`, `wrong`, `timeout` (a choice day), or `right`, `close`, `far`, `timeout` (a map day).
    pub result: String,
    pub choice: Option<usize>,
    pub tap: Option<[f64; 2]>,
    /// The tap's distance to the place, to a tenth.
    pub km: Option<f64>,
    pub ms: i64,
}

type State = Run<Entry>;

impl Puzzle {
    fn map_day(&self) -> bool {
        self.answer == "map"
    }

    /// A photo's time for its speed bonus, in ms: its own clock, or the whole game's ÷ the photos.
    fn photo_ms(&self) -> Frac {
        if self.clock == "per" {
            Frac::int(i128::from(self.clock_s) * 1000)
        } else {
            Frac::new(
                i128::from(self.clock_s) * 1000,
                i128::from(self.game_photos.max(1)),
            )
        }
    }

    fn speed_bonus(&self, t_ms: i64) -> i64 {
        let (end, fast) = (
            self.photo_ms(),
            Frac::int(i128::from(self.speed_full_s) * 1000),
        );
        if quiz::le(end, fast) {
            self.speed_bonus_max
        } else {
            quiz::even_bonus(t_ms, fast, end, self.speed_bonus_max)
        }
    }

    /// What a tap `tenths` of a km from the place earns, in points (La Promo's `map_points`).
    fn earns(&self, tenths: i64, t_ms: i64) -> i64 {
        let share = quiz::map_share(tenths, self.map_full_km, self.map_zero_km);
        if share.n <= 0 {
            return 0;
        }
        quiz::round_half_up(Frac::int(i128::from(self.points_right)).mul(share))
            + self.speed_bonus(t_ms)
    }
}

fn governorate(key: &str) -> &str {
    GOVERNORATES
        .iter()
        .find(|g| g.0 == key)
        .map_or(key, |g| g.1)
}

fn item_view(p: &Puzzle, s: &State) -> Value {
    let item = &p.photos[s.at];
    let removed = s
        .hinted(s.at, "fifty", "photo")
        .map_or(json!([]), |h| h["removed"].clone());
    let region = s
        .hinted(s.at, "region", "photo")
        .map(|h| json!({"governorate": h["governorate"], "name": h["name"]}));
    json!({"index": s.at, "path": item.path, "host": item.host, "width": item.width,
           "height": item.height, "credit": item.credit, "licence": item.licence,
           "choices": item.choices, "removed": removed, "region": region,
           "full": s.hinted(s.at, "reveal", "photo").is_some(),
           "shown_ms": s.shown_ms, "loaded": s.loaded})
}

fn answered_view(p: &Puzzle, e: &Entry) -> Value {
    let item = &p.photos[e.index];
    let map = p.map_day();
    json!({"index": e.index, "result": e.result, "choice": e.choice,
           "correct_choice": item.answer, "tap": e.tap, "km": e.km, "place": item.place,
           "governorate": item.governorate,
           "lat": map.then_some(item.lat).flatten(), "lng": map.then_some(item.lng).flatten(),
           "fact": p.show_fact.then_some(&item.fact), "ms": e.ms})
}

fn hint_lock(p: &Puzzle, s: &State, elapsed_ms: i64) -> Option<Value> {
    if s.finished || s.revealing {
        return Some(json!({"code": "between_photos"}));
    }
    (p.clock == "per" && elapsed_ms - s.shown_ms > p.clock_s * 1000 + ITEM_GRACE_MS)
        .then(|| json!({"code": "time_up"}))
}

/// Why a hint can't be given on the photo on screen whatever the clock says (None: it can).
fn hint_unavailable(p: &Puzzle, s: &State, key: &str) -> Option<Value> {
    if key == "fifty" && (p.map_day() || p.photos[0].choices.len() <= 2) {
        return Some(json!({"code": "hidden"}));
    }
    if key == "reveal" && p.reveal == "full" {
        return Some(json!({"code": "hidden"}));
    }
    s.hinted(s.at, key, "photo")
        .map(|_| json!({"code": "used"}))
}

pub struct GuessPlace;

impl Game for GuessPlace {
    type Settings = Settings;
    type Puzzle = Puzzle;
    type State = State;

    fn make(_seed: u64, s: &Settings, content: &Value) -> Result<Puzzle, String> {
        if !["per", "all"].contains(&s.clock.as_str())
            || !["full", "zoom", "blur"].contains(&s.reveal.as_str())
            || !(5..=900).contains(&s.clock_s)
            || !(1..=10).contains(&s.photos)
            || s.map_full_km < 0
        {
            return Err(
                "clock is per or all, clock_s 5 to 900, reveal full, zoom or blur, photos 1 to 10"
                    .into(),
            );
        }
        let day: Day =
            serde_json::from_value(content.clone()).map_err(|e| format!("bad `content`: {e}"))?;
        let p = Puzzle {
            answer: day.answer,
            photos: day.photos,
            relaxed: day.relaxed,
            clock: s.clock.clone(),
            clock_s: s.clock_s,
            show_fact: s.show_fact,
            reveal: s.reveal.clone(),
            game_photos: s.photos,
            points_right: s.points_right,
            speed_bonus_max: s.speed_bonus_max,
            speed_full_s: s.speed_full_s,
            map_full_km: s.map_full_km,
            map_zero_km: s.map_zero_km,
        };
        if Self::fits(&p, None) {
            Ok(p)
        } else {
            Err("bad `content.photos`: a choice day's photos need choices and the right one's place, a map day's a lat and lng".into())
        }
    }

    fn fits(p: &Puzzle, state: Option<&State>) -> bool {
        ["choice", "map"].contains(&p.answer.as_str())
            && !p.photos.is_empty()
            && p.clock_s > 0
            && p.game_photos > 0
            && p.photos.iter().all(|i| {
                if p.map_day() {
                    i.lat.is_some() && i.lng.is_some()
                } else {
                    i.choices.len() >= 2
                        && i.answer.is_some_and(|a| a < i.choices.len())
                        && i.fifty.iter().all(|&w| w < i.choices.len())
                }
            })
            && state.is_none_or(|s| {
                s.fits(p.photos.len())
                    && s.answers.iter().all(|e| {
                        e.index < p.photos.len()
                            && e.choice.is_none_or(|c| c < p.photos[e.index].choices.len())
                    })
            })
    }

    fn start(_p: &Puzzle) -> State {
        Run::new()
    }

    /// The photo on screen (never the place), the answers so far and the photos right.
    fn view(p: &Puzzle, s: &State) -> Value {
        let finished = s.finished || s.at >= p.photos.len();
        json!({"count": p.photos.len(), "position": s.at.min(p.photos.len()),
               "answer": p.answer,
               "photo": if finished { Value::Null } else { item_view(p, s) },
               "revealing": s.revealing && !finished,
               "answered": s.answers.iter().map(|e| answered_view(p, e)).collect::<Vec<_>>(),
               "right": s.answers.iter().filter(|e| e.result == "right").count(),
               "finished": finished})
    }

    /// `{choice: i}` (choice days) or `{tap: {lat, lng}}` (map days), null once its own time is up
    /// (`time_left` before it; the game's clock gives no such move). `{type: "shown", index}` says
    /// the photo is on screen: the wait since it was served is the move's `pause_ms` (5 s at
    /// most). `{type: "next"}` ends the reveal, off the clock. An answer after the photo's time
    /// and 1.5 s is a time out; after the game's own clock, it ends the game.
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
               "wrong": count("wrong"), "timeouts": count("timeout"),
               "answered": s.answers.len(), "photos": p.photos.len(), "log": s.answers})
    }

    /// Every photo of the day: its place (and fun fact), its credit and page, the player's answer
    /// (null: not reached).
    fn reveal(p: &Puzzle, s: &State) -> Value {
        let photos: Vec<Value> = p
            .photos
            .iter()
            .enumerate()
            .map(|(i, item)| {
                let e = s.answers.iter().find(|e| e.index == i);
                json!({"index": i, "place": item.place, "governorate": item.governorate,
                       "kind": item.kind, "path": item.path, "host": item.host,
                       "credit": item.credit, "licence": item.licence,
                       "source_url": item.source_url, "lat": item.lat, "lng": item.lng,
                       "fact": item.fact, "choices": item.choices,
                       "correct_choice": item.answer, "choice": e.and_then(|e| e.choice),
                       "tap": e.and_then(|e| e.tap), "km": e.and_then(|e| e.km),
                       "result": e.map(|e| &e.result)})
            })
            .collect();
        json!({"photos": photos})
    }

    /// `region`, `fifty` and `reveal`, each once a photo, for the photo on screen. `fifty` isn't
    /// on map days nor with two choices; `reveal` isn't when the photo shows whole from the start.
    fn hint_kinds(p: &Puzzle, s: &State, elapsed_ms: i64) -> Option<HintKinds> {
        let keys = ["region", "fifty", "reveal"]
            .into_iter()
            .filter_map(|key| {
                let why = hint_unavailable(p, s, key);
                why.as_ref()
                    .is_none_or(|w| w["code"] != "hidden")
                    .then_some(HintKind {
                        key,
                        unavailable: why,
                    })
            })
            .collect();
        Some(HintKinds {
            current_try: 1,
            lock: hint_lock(p, s, elapsed_ms),
            given: s.hints.len(),
            in_order: false,
            keys,
        })
    }

    /// `region` names the photo's governorate; `fifty` takes half the wrong choices away (one at
    /// least); `reveal` shows the whole photo at once.
    fn hint(
        p: &Puzzle,
        s: &State,
        key: &str,
        args: &Value,
    ) -> Option<Result<(State, Value), Refused>> {
        Some((|| {
            if !["region", "fifty", "reveal"].contains(&key) {
                return Err(refuse("no_hint", "Guess the Place has no such hint."));
            }
            let elapsed_ms = args.get("elapsed_ms").and_then(Value::as_i64).unwrap_or(0);
            if hint_lock(p, s, elapsed_ms).is_some() {
                return Err(refuse("hint_locked", "Hints are for the photo on screen."));
            }
            if let Some(why) = hint_unavailable(p, s, key) {
                return Err(refuse(
                    if why["code"] == "used" {
                        "used"
                    } else {
                        "no_hint"
                    },
                    "This hint isn't available now.",
                ));
            }
            let item = &p.photos[s.at];
            let hint = match key {
                "region" => json!({"photo": s.at, "governorate": item.governorate,
                                   "name": governorate(&item.governorate)}),
                "fifty" => {
                    let take = (item.fifty.len() / 2).max(1);
                    let mut removed: Vec<usize> = item.fifty.iter().take(take).copied().collect();
                    removed.sort_unstable();
                    json!({"photo": s.at, "removed": removed})
                }
                _ => json!({"photo": s.at, "full": true}),
            };
            Ok((s.with_hint(key, &hint), hint))
        })())
    }

    /// A player's own copy: the photos in an order of their own and each one's choices, the right
    /// place and the 50 / 50's wrong ones keeping their places.
    fn copy(p: &Puzzle, seed: u64) -> Option<Puzzle> {
        let mut rng = Rng::new(seed);
        let first = quiz::order(&mut rng, p.photos.len());
        let photos = quiz::permuted(&p.photos, &first)
            .into_iter()
            .map(|mut item| {
                if item.choices.len() >= 2 {
                    let order = quiz::order(&mut rng, item.choices.len());
                    item.choices = quiz::permuted(&item.choices, &order);
                    if item.choice_ids.len() == order.len() {
                        item.choice_ids = quiz::permuted(&item.choice_ids, &order);
                    }
                    item.answer = item.answer.map(|a| quiz::moved_to(a, &order));
                    item.fifty = item
                        .fifty
                        .iter()
                        .map(|&w| quiz::moved_to(w, &order))
                        .collect();
                }
                item
            })
            .collect();
        Some(Puzzle {
            photos,
            ..p.clone()
        })
    }

    /// The day against the bank as it is now (`content: {photos: [{photo_id, place, map_point}]}`,
    /// `map_point` whether the photo's place has one): a photo removed, or no map point on a map
    /// day (bad: build the day again), and what the build gave up (warn).
    fn issues(p: &Puzzle, args: &Value) -> Option<Vec<Value>> {
        let mut out = vec![];
        if let Some(now) = args
            .get("content")
            .and_then(|c| c.get("photos"))
            .and_then(Value::as_array)
        {
            for item in &p.photos {
                let found = now
                    .iter()
                    .find(|f| quiz::id_text(&f["photo_id"]) == item.photo_id);
                match found {
                    None => out.push(quiz::bad(
                        "photo_gone",
                        format!(
                            "The photo of {} was removed or turned off: build the day again.",
                            item.place
                        ),
                    )),
                    Some(f) if p.map_day() && f["map_point"] != json!(true) => {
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
            out.push(quiz::warn(
                &format!("relaxed_{code}"),
                match code.as_str() {
                    "level" => "The bank is short of places of a level for this day: it plays some of another.",
                    "tag" => "The bank is short of places of the day's kind: it plays some of other kinds.",
                    _ => "Some places play again within a week: add places to the bank.",
                },
            ));
        }
        Some(out)
    }
}

fn answer(p: &Puzzle, s: &State, mv: &Value, elapsed_ms: i64) -> Moved<State> {
    playing(s.finished)?;
    if mv.get("type").and_then(Value::as_str) == Some("shown") {
        return Ok(s.shown(mv, elapsed_ms, |r| item_view(p, r)));
    }
    if let Some(next) = s.start_move(mv, elapsed_ms, "photo", "Answer the photo first.", |r| {
        item_view(p, r)
    })? {
        return Ok(next);
    }
    let item = &p.photos[s.at];
    let map = p.map_day();
    let ask = if map {
        "Tap the map."
    } else {
        "Pick one of the places."
    };
    let Some(raw) = mv.get(if map { "tap" } else { "choice" }) else {
        return Err(refuse("invalid_move", ask));
    };
    if raw.is_null() && p.clock != "per" {
        return Err(refuse("invalid_move", ask));
    }
    let (mut choice, mut tap) = (None, None);
    if !raw.is_null() && map {
        tap = Some(
            quiz::parse_tap(raw).ok_or_else(|| refuse("invalid_tap", "Tap a point on the map."))?,
        );
    } else if !raw.is_null() {
        let c = quiz::is_int(Some(raw), 0, item.choices.len() as i64 - 1)
            .ok_or_else(|| refuse("invalid_move", ask))? as usize;
        let removed = s.hinted(s.at, "fifty", "photo").map(|h| &h["removed"]);
        if removed.is_some_and(|r| r.as_array().is_some_and(|r| r.contains(&json!(c)))) {
            return Err(refuse("invalid_move", "50 / 50 took that place away."));
        }
        choice = Some(c);
    }
    let t = (elapsed_ms - s.shown_ms).max(0);
    let photo_ms = p.clock_s * 1000;
    if raw.is_null() {
        quiz::ensure_time_up(t, photo_ms)?;
    }
    let late = p.clock == "per" && t > photo_ms + ITEM_GRACE_MS;
    let over = p.clock == "all" && elapsed_ms > photo_ms + ITEM_GRACE_MS;
    let pause = if late {
        (t - photo_ms).min(REVEAL_MAX_MS)
    } else {
        0
    };
    let mut km = None;
    let result = if raw.is_null() || late || over {
        "timeout"
    } else if let Some(at) = tap {
        let place = (item.lat.unwrap_or(0.0), item.lng.unwrap_or(0.0));
        let tenths = quiz::tenths(quiz::km(at, place));
        km = Some(tenths as f64 / 10.0);
        if tenths <= p.map_full_km * 10 {
            "right"
        } else if p.earns(tenths, t) > 0 {
            "close"
        } else {
            "far"
        }
    } else if choice == item.answer {
        "right"
    } else {
        "wrong"
    };
    let entry = Entry {
        index: s.at,
        result: result.into(),
        choice,
        tap: tap.filter(|_| !(late || over)).map(|(a, b)| [a, b]),
        km,
        ms: t,
    };
    let new = s.answered(entry.clone(), p.photos.len(), elapsed_ms, pause, over);
    let mut said = answered_view(p, &entry);
    said["correct"] = json!(result == "right");
    said["finished"] = json!(new.finished);
    Ok(quiz::moved(new, said, pause))
}
