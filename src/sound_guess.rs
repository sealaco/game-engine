//! Sound Guess: hear 3 seconds of an everyday Lebanese sound and pick what it is. A step game, one
//! sound at a time: every listen is a `play` move (the first, then the replays), the pick is
//! checked at once, and the answer shows off the clock until `next`. The same rules as La Promo's
//! `apps/api/app/games/sound_guess/game.py` (tests/contract/sound_guess.rs checks them against
//! it). Points (a right pick's, more when it was heard once) are the caller's: `result` has the
//! picks and the listens of each. A sound's address (`url`) is the caller's own: the engine works
//! with the `clip` code.
//!
//! `content` is the day as La Promo's `generate` builds it, `{sounds: [{key, clip, url, choices,
//! answer}]}`, or the game's sounds `{bank: [{key, answer, clip, url}]}`, the engine then picks
//! `settings.sounds` of them by the seed and gives each its name among `settings.choices` names.

use crate::game::{Game, Moved, refuse};
use crate::quiz::{self, Run};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Deserialize)]
#[serde(default)]
pub struct Settings {
    pub sounds: usize,
    pub choices: usize,
    /// Listens after the first.
    pub replays: i64,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            sounds: 5,
            choices: 4,
            replays: 2,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Item {
    pub key: String,
    pub clip: String,
    #[serde(default)]
    pub url: Option<String>,
    pub choices: Vec<String>,
    pub answer: usize,
}

#[derive(Deserialize)]
struct Day {
    sounds: Vec<Item>,
}

#[derive(Deserialize, Clone)]
struct Sound {
    key: String,
    answer: String,
    clip: String,
    #[serde(default)]
    url: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Puzzle {
    pub sounds: Vec<Item>,
    /// Listens a sound has: the first and the replays.
    pub listens: i64,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Entry {
    pub index: usize,
    /// `right` or `wrong`.
    pub result: String,
    pub choice: usize,
    /// Listens before the pick.
    pub plays: i64,
    pub ms: i64,
}

type State = Run<Entry>;

fn item_view(p: &Puzzle, s: &State) -> Value {
    let item = &p.sounds[s.at];
    json!({"index": s.at, "clip": item.clip, "url": item.url, "choices": item.choices,
           "plays": s.plays, "plays_left": (p.listens - s.plays).max(0), "shown_ms": s.shown_ms})
}

fn answered_view(p: &Puzzle, e: &Entry) -> Value {
    let item = &p.sounds[e.index];
    json!({"index": e.index, "result": e.result, "choice": e.choice, "correct_choice": item.answer,
           "answer": item.choices[item.answer], "plays": e.plays})
}

/// A sound as the day keeps it: its clip, its name among `choices` names, the right one's place.
fn item_of(rng: &mut Rng, sound: &Sound, bank: &[Sound], choices: usize) -> Item {
    let others: Vec<&str> = bank
        .iter()
        .filter(|o| o.key != sound.key)
        .map(|o| o.answer.as_str())
        .collect();
    let mut options = vec![sound.answer.clone()];
    options.extend(
        rng.sample(&others, choices - 1)
            .into_iter()
            .map(String::from),
    );
    rng.shuffle(&mut options);
    let answer = options.iter().position(|o| *o == sound.answer).unwrap_or(0);
    Item {
        key: sound.key.clone(),
        clip: sound.clip.clone(),
        url: sound.url.clone(),
        choices: options,
        answer,
    }
}

pub struct SoundGuess;

impl Game for SoundGuess {
    type Settings = Settings;
    type Puzzle = Puzzle;
    type State = State;

    fn make(seed: u64, s: &Settings, content: &Value) -> Result<Puzzle, String> {
        if !(3..=10).contains(&s.sounds)
            || !(3..=4).contains(&s.choices)
            || !(0..=3).contains(&s.replays)
        {
            return Err("sounds is 3 to 10, choices 3 or 4, replays 0 to 3".into());
        }
        let sounds = if content.get("sounds").is_some() {
            let day: Day = serde_json::from_value(content.clone())
                .map_err(|e| format!("bad `content`: {e}"))?;
            day.sounds
        } else {
            let bank: Vec<Sound> = serde_json::from_value(content["bank"].clone())
                .map_err(|e| format!("bad `content`: {e}"))?;
            if bank.len() < s.sounds || bank.len() < s.choices {
                return Err(format!(
                    "The game has {} sounds; a game asks {}.",
                    bank.len(),
                    s.sounds.max(s.choices)
                ));
            }
            let mut rng = Rng::new(seed);
            let chosen = rng.sample(&bank, s.sounds);
            chosen
                .iter()
                .map(|sound| item_of(&mut rng, sound, &bank, s.choices))
                .collect()
        };
        let p = Puzzle {
            sounds,
            listens: 1 + s.replays,
        };
        if Self::fits(&p, None) {
            Ok(p)
        } else {
            Err(
                "bad `content.sounds`: each needs choices (two or more) and the right one's place"
                    .into(),
            )
        }
    }

    fn fits(p: &Puzzle, state: Option<&State>) -> bool {
        !p.sounds.is_empty()
            && p.listens >= 1
            && p.sounds
                .iter()
                .all(|i| i.choices.len() >= 2 && i.answer < i.choices.len())
            && state.is_none_or(|s| {
                s.fits(p.sounds.len())
                    && s.answers.iter().all(|e| {
                        e.index < p.sounds.len() && e.choice < p.sounds[e.index].choices.len()
                    })
            })
    }

    fn start(_p: &Puzzle) -> State {
        Run::new()
    }

    /// The sound on screen (its clip and the names, never which is right), the answers so far.
    fn view(p: &Puzzle, s: &State) -> Value {
        let finished = s.finished || s.at >= p.sounds.len();
        json!({"count": p.sounds.len(), "position": s.at.min(p.sounds.len()),
               "sound": if finished { Value::Null } else { item_view(p, s) },
               "revealing": s.revealing && !finished,
               "answered": s.answers.iter().map(|e| answered_view(p, e)).collect::<Vec<_>>(),
               "right": s.answers.iter().filter(|e| e.result == "right").count(),
               "finished": finished})
    }

    /// `{type: "play", index}`: a listen of the sound on screen (the first, then the replays;
    /// `no_replays` past them). `{index, choice}`: the pick, checked at once (`wrong_sound` for
    /// another sound than the one on screen). `{type: "next"}` ends the answer's reveal, off the
    /// clock (`pause_ms`), and serves the next sound with no listens.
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
        let right = s.answers.iter().filter(|e| e.result == "right").count();
        let once = s
            .answers
            .iter()
            .filter(|e| e.result == "right" && e.plays <= 1)
            .count();
        json!({"right": right, "wrong": s.answers.len() - right, "heard_once": once,
               "answered": s.answers.len(), "sounds": p.sounds.len(), "log": s.answers})
    }

    /// Every sound of the day: its name and the names, the player's pick and listens (null: not
    /// answered).
    fn reveal(p: &Puzzle, s: &State) -> Value {
        let sounds: Vec<Value> = p
            .sounds
            .iter()
            .enumerate()
            .map(|(i, item)| {
                let e = s.answers.iter().find(|e| e.index == i);
                json!({"index": i, "answer": item.choices[item.answer], "choices": item.choices,
                       "correct_choice": item.answer, "choice": e.map(|e| e.choice),
                       "result": e.map(|e| &e.result), "plays": e.map_or(0, |e| e.plays)})
            })
            .collect();
        json!({"sounds": sounds})
    }

    /// A player's own copy: the sounds in an order of their own and each one's names, the right
    /// answer keeping its name.
    fn copy(p: &Puzzle, seed: u64) -> Option<Puzzle> {
        let mut rng = Rng::new(seed);
        let first = quiz::order(&mut rng, p.sounds.len());
        let sounds = quiz::permuted(&p.sounds, &first)
            .into_iter()
            .map(|mut item| {
                if item.choices.len() >= 2 {
                    let order = quiz::order(&mut rng, item.choices.len());
                    item.choices = quiz::permuted(&item.choices, &order);
                    item.answer = quiz::moved_to(item.answer, &order);
                }
                item
            })
            .collect();
        Some(Puzzle {
            sounds,
            ..p.clone()
        })
    }

    /// A note when the day's sounds have no recording (`url`): the web app plays a made-up one.
    fn issues(p: &Puzzle, _args: &Value) -> Option<Vec<Value>> {
        let missing = p
            .sounds
            .iter()
            .filter(|i| i.url.as_deref().is_none_or(str::is_empty))
            .count();
        Some(if missing == 0 {
            vec![]
        } else {
            vec![quiz::info(
                "placeholder_sounds",
                format!(
                    "{missing} of the day's sounds have no recording: the web app plays a made-up one."
                ),
            )]
        })
    }
}

fn answer(p: &Puzzle, s: &State, mv: &Value, elapsed_ms: i64) -> Moved<State> {
    if let Some(next) = s.start_move(mv, elapsed_ms, "sound", "Pick an answer first.", |r| {
        item_view(p, r)
    })? {
        return Ok(next);
    }
    let n = p.sounds.len() as i64;
    if quiz::is_int(mv.get("index"), 0, n - 1) != Some(s.at as i64) {
        return Err(refuse("wrong_sound", "That isn't the sound on screen."));
    }
    if mv.get("type").and_then(Value::as_str) == Some("play") {
        if s.plays >= p.listens {
            return Err(refuse("no_replays", "No replays left: pick an answer."));
        }
        let mut played = s.clone();
        played.plays += 1;
        let said =
            json!({"index": s.at, "plays": played.plays, "plays_left": p.listens - played.plays});
        return Ok(quiz::moved(played, said, 0));
    }
    let item = &p.sounds[s.at];
    let choice = quiz::is_int(mv.get("choice"), 0, item.choices.len() as i64 - 1)
        .ok_or_else(|| refuse("invalid_move", "Pick one of the answers."))?
        as usize;
    let entry = Entry {
        index: s.at,
        result: if choice == item.answer {
            "right"
        } else {
            "wrong"
        }
        .into(),
        choice,
        plays: s.plays,
        ms: (elapsed_ms - s.shown_ms).max(0),
    };
    let new = s.answered(entry.clone(), p.sounds.len(), elapsed_ms, 0, false);
    let mut said = answered_view(p, &entry);
    said["finished"] = json!(new.finished);
    Ok(quiz::moved(new, said, 0))
}
