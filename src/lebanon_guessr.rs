//! Lebanon Guessr: photos of real places in Lebanon, one at a time; drop a pin where each one is on
//! the map. A step game: each photo has its own clock from when it is on screen (`shown` takes the
//! load off the clock), a pin is judged by its distance alone, and the place, its spot and the km
//! show off the clock until `next`. The same rules as La Promo's
//! `apps/api/app/games/lebanon_guessr/game.py` (tests/contract/lebanon_guessr.rs checks them
//! against it). Points are the caller's; a pin's `result` (`right`, `close` or `far`) and its
//! `km` are La Promo's. A photo's address is the caller's own (`addressed`): the engine's views
//! carry the content's `path` and `host` as they are.
//!
//! `content` is the day as La Promo's `generate` builds it: `{photos: [{photo_id, place_id, slug,
//! path, host, width, height, credit, licence, source_url, place, governorate, kind, level, lat,
//! lng, fact, checked}], relaxed}`. Which photos play on which day stays with the caller.

use crate::arith::Frac;
use crate::game::{Game, Moved, playing, refuse};
use crate::quiz::{self, ITEM_GRACE_MS, REVEAL_MAX_MS, Run};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Deserialize)]
#[serde(default)]
pub struct Settings {
    pub clock_s: i64,
    /// Read only to tell a pin that earns something (`close`) from one that doesn't (`far`).
    pub points_photo: i64,
    pub full_km: i64,
    pub zero_km: i64,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            clock_s: 30,
            points_photo: 200,
            full_km: 1,
            zero_km: 50,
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
    pub lat: f64,
    pub lng: f64,
    #[serde(default)]
    pub fact: Option<String>,
    #[serde(default)]
    pub checked: bool,
}

#[derive(Deserialize)]
struct Day {
    photos: Vec<Item>,
    #[serde(default)]
    relaxed: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Puzzle {
    pub photos: Vec<Item>,
    #[serde(default)]
    pub relaxed: Vec<String>,
    pub clock_s: i64,
    pub points_photo: i64,
    pub full_km: i64,
    pub zero_km: i64,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Entry {
    pub index: usize,
    /// `right`, `close`, `far` or `timeout`.
    pub result: String,
    pub tap: Option<[f64; 2]>,
    /// The pin's distance to the place, to a tenth.
    pub km: Option<f64>,
    pub ms: i64,
}

type State = Run<Entry>;

fn item_view(p: &Puzzle, s: &State) -> Value {
    let item = &p.photos[s.at];
    json!({"index": s.at, "path": item.path, "host": item.host, "width": item.width,
           "height": item.height, "credit": item.credit, "licence": item.licence,
           "choices": [], "removed": [], "region": null, "full": true,
           "shown_ms": s.shown_ms, "loaded": s.loaded})
}

fn answered_view(p: &Puzzle, e: &Entry) -> Value {
    let item = &p.photos[e.index];
    json!({"index": e.index, "result": e.result, "choice": null, "correct_choice": null,
           "tap": e.tap, "km": e.km, "place": item.place, "governorate": item.governorate,
           "lat": item.lat, "lng": item.lng, "fact": item.fact, "ms": e.ms})
}

pub struct LebanonGuessr;

impl Game for LebanonGuessr {
    type Settings = Settings;
    type Puzzle = Puzzle;
    type State = State;

    fn make(_seed: u64, s: &Settings, content: &Value) -> Result<Puzzle, String> {
        if !(1..=900).contains(&s.clock_s) || s.full_km < 0 || s.zero_km < 0 || s.points_photo < 0 {
            return Err(
                "clock_s is 1 to 900; full_km, zero_km and points_photo are not negative".into(),
            );
        }
        let day: Day =
            serde_json::from_value(content.clone()).map_err(|e| format!("bad `content`: {e}"))?;
        let p = Puzzle {
            photos: day.photos,
            relaxed: day.relaxed,
            clock_s: s.clock_s,
            points_photo: s.points_photo,
            full_km: s.full_km,
            zero_km: s.zero_km,
        };
        if Self::fits(&p, None) {
            Ok(p)
        } else {
            Err("bad `content.photos`: each needs a lat and lng".into())
        }
    }

    fn fits(p: &Puzzle, state: Option<&State>) -> bool {
        !p.photos.is_empty()
            && p.clock_s > 0
            && state.is_none_or(|s| {
                s.fits(p.photos.len()) && s.answers.iter().all(|e| e.index < p.photos.len())
            })
    }

    fn start(_p: &Puzzle) -> State {
        Run::new()
    }

    /// The photo on screen (never the place), the answers so far and the pins right.
    fn view(p: &Puzzle, s: &State) -> Value {
        let finished = s.finished || s.at >= p.photos.len();
        json!({"count": p.photos.len(), "position": s.at.min(p.photos.len()), "answer": "map",
               "photo": if finished { Value::Null } else { item_view(p, s) },
               "revealing": s.revealing && !finished,
               "answered": s.answers.iter().map(|e| answered_view(p, e)).collect::<Vec<_>>(),
               "right": s.answers.iter().filter(|e| e.result == "right").count(),
               "finished": finished})
    }

    /// `{tap: {lat, lng}}`, or `{tap: null}` once the photo's own time is up (`time_left` before
    /// it). `{type: "shown", index}` says the photo is on screen: the wait since it was served is
    /// the move's `pause_ms` (5 s at most). `{type: "next"}` ends the reveal, off the clock. A pin
    /// after the photo's time and 1.5 s is a time out (and the pause is the wait past the time).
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
               "photos": p.photos.len(), "log": s.answers})
    }

    /// Every photo of the day: its place (and fact), its credit and page, the player's pin (null:
    /// not reached).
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
                       "fact": item.fact, "tap": e.and_then(|e| e.tap),
                       "km": e.and_then(|e| e.km), "result": e.map(|e| &e.result)})
            })
            .collect();
        json!({"photos": photos})
    }

    /// A player's own copy: the photos in an order of their own.
    fn copy(p: &Puzzle, seed: u64) -> Option<Puzzle> {
        let order = quiz::order(&mut Rng::new(seed), p.photos.len());
        Some(Puzzle {
            photos: quiz::permuted(&p.photos, &order),
            ..p.clone()
        })
    }

    /// The day against the bank as it is now (`content: {photos: [{photo_id, place, map_point}]}`,
    /// `map_point` whether the photo's place has one): a photo removed or its place without a map
    /// point (bad: build the day again), and what the build gave up (warn, note).
    fn issues(p: &Puzzle, args: &Value) -> Option<Vec<Value>> {
        let mut out = vec![];
        if let Some(now) = args
            .get("content")
            .and_then(|c| c.get("photos"))
            .and_then(Value::as_array)
        {
            for item in &p.photos {
                match now
                    .iter()
                    .find(|f| quiz::id_text(&f["photo_id"]) == item.photo_id)
                {
                    None => out.push(quiz::bad(
                        "photo_gone",
                        format!(
                            "The photo of {} was removed or turned off: build the day again.",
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
            out.push(if code == "unchecked" {
                quiz::info(
                    "relaxed_unchecked",
                    "A map point not checked yet is played: check the bank's map points.",
                )
            } else {
                quiz::warn(
                    &format!("relaxed_{code}"),
                    "Some places play again within a week: add places with a photo and a map point.",
                )
            });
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
    let Some(raw) = mv.get("tap") else {
        return Err(refuse("invalid_move", "Tap the map."));
    };
    let tap = if raw.is_null() {
        None
    } else {
        Some(quiz::parse_tap(raw).ok_or_else(|| refuse("invalid_tap", "Tap a point on the map."))?)
    };
    let t = (elapsed_ms - s.shown_ms).max(0);
    let photo_ms = p.clock_s * 1000;
    if tap.is_none() {
        quiz::ensure_time_up(t, photo_ms)?;
    }
    let late = t > photo_ms + ITEM_GRACE_MS;
    let pause = if late {
        (t - photo_ms).min(REVEAL_MAX_MS)
    } else {
        0
    };
    let item = &p.photos[s.at];
    let mut km = None;
    let result = match tap {
        Some(at) if !late => {
            let tenths = quiz::tenths(quiz::km(at, (item.lat, item.lng)));
            km = Some(tenths as f64 / 10.0);
            let share = quiz::map_share(tenths, p.full_km, p.zero_km);
            let points = quiz::round_half_up(Frac::int(i128::from(p.points_photo)).mul(share));
            if tenths <= p.full_km * 10 {
                "right"
            } else if points > 0 {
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
    let new = s.answered(entry.clone(), p.photos.len(), elapsed_ms, pause, false);
    let mut said = answered_view(p, &entry);
    said["correct"] = json!(result == "right");
    said["finished"] = json!(new.finished);
    Ok(quiz::moved(new, said, pause))
}
