//! Go / No-Go: one or two shapes flash at a time; tap the green circle itself, fast, and hold back
//! when there is none. A step game: a trial starts when it is served (`ready`), its shapes show
//! after the lead and the wait, and the phone's tap (on a shape or beside them) or `hold` once they
//! are gone is judged against that clock. A tap before the shapes could show is an early tap; one
//! long after they went counts as none. The same rules as La Promo's
//! `apps/api/app/games/go_no_go/game.py` (tests/contract/go_no_go.rs checks them against it).
//! Points (right answers, speed, streaks, less the false and early taps) and `fast_play` are the
//! caller's: `result` has the tallies, each hit's reaction (`hit_rts`) and the streaks (`runs`).
//! A puzzle from before pairs (a trial with one `look` at `x`, `y`) isn't read.

use crate::game::{Game, Moved, Step, playing, refuse, round_half_even, whole};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const READY_MS: i64 = 1_400; // "Get ready" before the first trial (and a resumed one)
const LEAD_MS: i64 = 500; // a trial's verdict shows this long before the next one's wait
const EARLY_MS: i64 = 500; // "Too early!" shows this long before the trial's wait starts again
const MIN_RT_MS: i64 = 100; // a tap this soon after the shape could show is a guess, not a reaction
const LATE_MS: i64 = 1_500; // a tap this long after the shape went (the network's share) still counts
const HOLD_SLACK_MS: i64 = 50; // the server's clock rounding for "the shape is gone"
const FAST_HITS: usize = 10; // flagged for review (`timing`): this many hits at a median reaction under
const FAST_RT_MS: i64 = 150; // this, which the network's delay only lengthens: no person reacts that fast
const APART: f64 = 0.6; // two shapes sit this far apart one way at least
const ACTIONS: [&str; 4] = ["ready", "early", "tap", "hold"];

const GO: (&str, &str) = ("circle", "green");

fn decoys(kind: &str) -> &'static [(&'static str, &'static str)] {
    match kind {
        "easy" => &[("circle", "red")],
        "shapes" => &[
            ("circle", "red"),
            ("square", "green"),
            ("triangle", "green"),
            ("square", "red"),
        ],
        _ => &[
            ("circle", "red"),
            ("square", "green"),
            ("triangle", "green"),
            ("circle", "teal"),
            ("circle", "lime"),
            ("circle", "blue"),
        ],
    }
}

#[derive(Deserialize)]
#[serde(default)]
pub struct Settings {
    pub time_limit_s: i64,
    pub trials: usize,
    /// Share of trials not to tap, in %.
    pub nogo_share: i64,
    pub min_delay: i64,
    pub max_delay: i64,
    /// How long a shape stays: the time to tap a go.
    pub display_ms: i64,
    /// `easy`, `shapes` or `tricky`.
    pub decoys: String,
    /// Off: every shape in the centre.
    pub random_pos: bool,
    /// Share of trials showing two shapes, in %.
    pub double_share: i64,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            time_limit_s: 150,
            trials: 30,
            nogo_share: 30,
            min_delay: 600,
            max_delay: 2000,
            display_ms: 700,
            decoys: "shapes".into(),
            random_pos: true,
            double_share: 40,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Shape {
    pub shape: String,
    pub color: String,
    pub x: f64,
    pub y: f64,
}

impl Shape {
    fn is_go(&self) -> bool {
        (self.shape.as_str(), self.color.as_str()) == GO
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Trial {
    pub go: bool,
    pub shapes: Vec<Shape>,
    /// The wait before the shapes show, in ms.
    pub delay: i64,
}

/// La Promo's content (the trials) and the numbers the rules need.
#[derive(Serialize, Deserialize, Debug, PartialEq)]
pub struct Puzzle {
    pub trials: Vec<Trial>,
    #[serde(default = "a_hundred_fifty")]
    pub time_limit_s: i64,
    #[serde(default = "seven_hundred")]
    pub display_ms: i64,
    #[serde(default = "shapes")]
    pub decoys: String,
    #[serde(default = "yes")]
    pub random_pos: bool,
}

fn a_hundred_fifty() -> i64 {
    150
}
fn seven_hundred() -> i64 {
    700
}
fn shapes() -> String {
    "shapes".into()
}
fn yes() -> bool {
    true
}

#[derive(Serialize, Deserialize, Clone)]
pub struct State {
    /// The trial being played.
    pub at: usize,
    /// The clock when it was served (none: not yet, `ready` serves it).
    pub served_at: Option<i64>,
    /// What shows before its wait starts.
    pub lead_ms: i64,
    pub hits: usize,
    pub misses: usize,
    pub stops: usize,
    pub commissions: usize,
    pub early: usize,
    /// One entry a trial played: [the clock, its result, the server's reaction, the reaction its
    /// speed points use].
    pub log: Vec<(i64, String, i64, i64)>,
    pub finished: bool,
    /// `trials` or `time`.
    pub end: Option<String>,
}

/// The streak now, the best one and every run of right answers (a miss or a false tap ends one).
fn streaks(log: &[(i64, String, i64, i64)]) -> (usize, usize, Vec<usize>) {
    let (mut run, mut best, mut runs) = (0, 0, vec![]);
    for e in log {
        if e.1 == "hit" || e.1 == "stop" {
            run += 1;
            best = best.max(run);
        } else if run > 0 {
            runs.push(run);
            run = 0;
        }
    }
    if run > 0 {
        runs.push(run);
    }
    (run, best, runs)
}

/// Each hit's reaction for its speed points.
fn hit_rts(log: &[(i64, String, i64, i64)]) -> Vec<i64> {
    log.iter().filter(|e| e.1 == "hit").map(|e| e.3).collect()
}

fn round_div(num: i64, den: i64) -> i64 {
    (2 * num + den) / (2 * den)
}

impl Puzzle {
    fn trial_view(&self, index: usize) -> Value {
        let Some(t) = self.trials.get(index) else {
            return Value::Null;
        };
        let lead = t.shapes.iter().find(|s| s.is_go()).unwrap_or(&t.shapes[0]);
        json!({"index": index, "delay": t.delay, "shapes": t.shapes,
               "look": {"shape": lead.shape, "color": lead.color}, "x": lead.x, "y": lead.y})
    }
}

fn spots(rng: &mut Rng, count: usize, random_pos: bool) -> Vec<(f64, f64)> {
    if !random_pos {
        return if count == 1 {
            vec![(0.5, 0.5)]
        } else {
            vec![(0.1, 0.5), (0.9, 0.5)]
        };
    }
    let third = |rng: &mut Rng| (rng.unit() * 1000.0 + 0.5).floor() / 1000.0;
    loop {
        let found: Vec<(f64, f64)> = (0..count).map(|_| (third(rng), third(rng))).collect();
        if count == 1 {
            return found;
        }
        let ((ax, ay), (bx, by)) = (found[0], found[1]);
        if (ax - bx).abs() >= APART || (ay - by).abs() >= APART {
            return found;
        }
    }
}

/// The trials: exactly the asked share of no-gos and of pairs, the first one always a lone green
/// circle.
fn make_trials(rng: &mut Rng, s: &Settings) -> Vec<Trial> {
    let n = s.trials;
    let nogo_count = ((2 * s.nogo_share * n as i64 + 100) / 200) as usize;
    let mut nogo = vec![false; n];
    for k in rng.sample(&(0..n).collect::<Vec<_>>(), (n - 1).min(nogo_count)) {
        nogo[k] = true;
    }
    if nogo[0] {
        // the game starts with what to do
        let j = nogo.iter().position(|&x| !x).unwrap();
        nogo.swap(0, j);
    }
    let doubles = round_div(s.double_share * n as i64, 100);
    let nogos_all = nogo_count as i64;
    let go_all = n as i64 - nogos_all;
    let mut with_go = (go_all - 1).min(round_div(doubles, 2));
    let without = nogos_all.min(doubles - with_go);
    with_go = (go_all - 1).min(doubles - without);
    let gos: Vec<usize> = (1..n).filter(|&i| !nogo[i]).collect();
    let nogos: Vec<usize> = (0..n).filter(|&i| nogo[i]).collect();
    let mut pairs = rng.sample(&gos, (with_go.max(0) as usize).min(gos.len()));
    pairs.extend(rng.sample(&nogos, (without.max(0) as usize).min(nogos.len())));
    let pool = decoys(&s.decoys);
    let hi = s.min_delay.max(s.max_delay);
    let look = |(shape, color): (&str, &str)| (shape.to_string(), color.to_string());
    let mut trials = vec![];
    for (i, &ng) in nogo.iter().enumerate() {
        let mut looks: Vec<(String, String)> = if !pairs.contains(&i) {
            vec![look(if ng { *rng.pick(pool) } else { GO })]
        } else if ng {
            if pool.len() > 1 {
                rng.sample(pool, 2).into_iter().map(look).collect()
            } else {
                vec![look(pool[0]), look(pool[0])]
            }
        } else {
            let mut both = vec![look(GO), look(*rng.pick(pool))];
            rng.shuffle(&mut both);
            both
        };
        let delay = rng.between(s.min_delay, hi);
        let at = spots(rng, looks.len(), s.random_pos);
        let shapes = looks
            .drain(..)
            .zip(at)
            .map(|((shape, color), (x, y))| Shape { shape, color, x, y })
            .collect();
        trials.push(Trial {
            go: !ng,
            shapes,
            delay,
        });
    }
    trials
}

pub struct GoNoGo;

impl Game for GoNoGo {
    type Settings = Settings;
    type Puzzle = Puzzle;
    type State = State;

    /// Ten hits or more whose median reaction, even with the network's delay in it, was under
    /// 150 ms: quicker than a person reacts.
    fn timing(_p: &Puzzle, s: Option<&State>) -> Option<Value> {
        let mut rts: Vec<i64> = s.map_or(vec![], |s| {
            s.log.iter().filter(|e| e.1 == "hit").map(|e| e.2).collect()
        });
        rts.sort_unstable();
        let fast = if rts.len() < FAST_HITS || rts[rts.len() / 2] >= FAST_RT_MS {
            json!({})
        } else {
            json!({"quick_taps": format!("{} hits, median reaction {} ms", rts.len(), rts[rts.len() / 2])})
        };
        Some(json!({"min_time_ms": 0, "fast_play": fast}))
    }

    fn make(seed: u64, s: &Settings, _content: &Value) -> Result<Puzzle, String> {
        if !(30..=300).contains(&s.time_limit_s)
            || !(10..=60).contains(&s.trials)
            || !(10..=60).contains(&s.nogo_share)
            || !(300..=2000).contains(&s.min_delay)
            || !(800..=4000).contains(&s.max_delay)
            || !(300..=1500).contains(&s.display_ms)
            || !["easy", "shapes", "tricky"].contains(&s.decoys.as_str())
            || !(0..=80).contains(&s.double_share)
        {
            return Err("time_limit_s 30 to 300, trials 10 to 60, nogo_share 10 to 60, min_delay 300 to 2000, max_delay 800 to 4000, display_ms 300 to 1500, decoys easy, shapes or tricky, double_share 0 to 80".into());
        }
        Ok(Puzzle {
            trials: make_trials(&mut Rng::new(seed), s),
            time_limit_s: s.time_limit_s,
            display_ms: s.display_ms,
            decoys: s.decoys.clone(),
            random_pos: s.random_pos,
        })
    }

    fn fits(p: &Puzzle, state: Option<&State>) -> bool {
        !p.trials.is_empty()
            && p.time_limit_s > 0
            && p.display_ms > 0
            && p.trials
                .iter()
                .all(|t| !t.shapes.is_empty() && t.shapes.len() <= 2)
            && state.is_none_or(|s| s.at < p.trials.len() || s.finished && s.at <= p.trials.len())
    }

    fn start(_p: &Puzzle) -> State {
        State {
            at: 0,
            served_at: None,
            lead_ms: READY_MS,
            hits: 0,
            misses: 0,
            stops: 0,
            commissions: 0,
            early: 0,
            log: vec![],
            finished: false,
            end: None,
        }
    }

    /// The trial on screen (the phone shows its shapes once its wait is over), the tallies and the
    /// streak.
    fn view(p: &Puzzle, s: &State) -> Value {
        json!({"trials": p.trials.len(), "at": s.at,
               "trial": if s.finished { Value::Null } else { p.trial_view(s.at) },
               "display_ms": p.display_ms, "decoys": p.decoys, "random_pos": p.random_pos,
               "ready_ms": READY_MS, "lead_ms": LEAD_MS, "early_ms": EARLY_MS,
               "hits": s.hits, "misses": s.misses, "stops": s.stops,
               "commissions": s.commissions, "early": s.early,
               "streak": streaks(&s.log).0, "finished": s.finished})
    }

    /// `{index, action}` for the trial on screen: `ready` (re)starts it (the first one, a resumed
    /// one), `early` a tap in its wait, `tap` a tap while its shapes show (`target`: the shape
    /// tapped, null beside them; `rt`: the phone's reaction), `hold` no tap until they went (too
    /// soon: `too_soon`). The answer says the `result` (`hit`, `miss`, `stop`, `commission`,
    /// `early`, `ready`) and serves the next trial.
    fn step(
        p: &Puzzle,
        s: &State,
        mv: &Value,
        elapsed_ms: i64,
        _args: &Value,
    ) -> Option<Moved<State>> {
        Some(go(p, s, mv, elapsed_ms))
    }

    /// The tallies (`hits`, `misses`, `stops` held back right, `commissions` false taps, `early`
    /// taps), the `trials` and how many were `go_trials`, the `best_streak` and every `runs` of
    /// right answers, each hit's reaction (`hit_rts`, what its speed points use) and every trial's
    /// `log` (`[clock, result, the server's reaction, the reaction used]`).
    fn result(p: &Puzzle, s: &State) -> Value {
        let go_trials = p.trials.iter().filter(|t| t.go).count();
        let (_, best, runs) = streaks(&s.log);
        json!({"hits": s.hits, "misses": s.misses, "stops": s.stops, "commissions": s.commissions,
               "early": s.early, "trials": p.trials.len(), "go_trials": go_trials,
               "nogo_trials": p.trials.len() - go_trials, "best_streak": best, "runs": runs,
               "hit_rts": hit_rts(&s.log), "log": s.log, "end": s.end})
    }

    fn reveal(p: &Puzzle, s: &State) -> Value {
        let go_trials = p.trials.iter().filter(|t| t.go).count();
        let rts = hit_rts(&s.log);
        json!({"hits": s.hits, "misses": s.misses, "stops": s.stops, "commissions": s.commissions,
               "early": s.early, "trials": p.trials.len(), "go_trials": go_trials,
               "nogo_trials": p.trials.len() - go_trials, "best_streak": streaks(&s.log).1,
               "avg_rt": if rts.is_empty() { Value::Null } else {
                   json!(round_half_even(rts.iter().sum::<i64>() as f64 / rts.len() as f64)) }})
    }
}

/// A trial's result. A tap counts on the green circle itself (`target`); a tap on another shape or
/// beside them is a false tap, even when the circle shows.
fn judge(t: &Trial, mv: &Value, action: &str, in_time: bool) -> &'static str {
    if action == "hold" {
        return if t.go { "miss" } else { "stop" };
    }
    let on_go = match mv.get("target") {
        Some(target) => whole(Some(target), 0, t.shapes.len() as i64 - 1)
            .is_some_and(|k| t.shapes[k as usize].is_go()),
        None => t.go,
    };
    if !on_go {
        "commission"
    } else if in_time {
        "hit"
    } else {
        "miss"
    }
}

fn go(p: &Puzzle, s: &State, mv: &Value, elapsed_ms: i64) -> Moved<State> {
    playing(s.finished)?;
    let index = whole(mv.get("index"), 0, 10_000)
        .ok_or_else(|| refuse("invalid_move", "Say which trial this is (its index)."))?;
    if index as usize != s.at {
        return Err(refuse("wrong_trial", "That isn't the trial on screen."));
    }
    let action = mv
        .get("action")
        .and_then(Value::as_str)
        .filter(|a| ACTIONS.contains(a))
        .ok_or_else(|| refuse("invalid_move", "Send ready, early, tap or hold."))?;
    let limit_ms = p.time_limit_s * 1000;
    if elapsed_ms > limit_ms + LATE_MS {
        let over = State {
            finished: true,
            end: Some("time".into()),
            ..s.clone()
        };
        return Ok(Step {
            state: over,
            answer: json!({"index": s.at, "time_up": true}),
            finished: true,
            pause_ms: 0,
        });
    }
    let trial = &p.trials[s.at];
    if action == "ready" {
        let mut new = State {
            served_at: Some(elapsed_ms),
            lead_ms: READY_MS,
            ..s.clone()
        };
        if let Some(served) = s.served_at {
            // starting a trial again once its shape could have shown (a reload, or a phone that
            // skips a miss) is a free second go otherwise: it counts as an early tap
            if elapsed_ms >= served + s.lead_ms + trial.delay {
                new.early += 1;
            }
        }
        return Ok(Step {
            state: new,
            answer: json!({"index": s.at, "result": "ready", "lead_ms": READY_MS}),
            finished: false,
            pause_ms: 0,
        });
    }
    let served = s
        .served_at
        .ok_or_else(|| refuse("not_ready", "Start the trial first."))?;
    let shows_at = served + s.lead_ms + trial.delay;
    if action == "early" || (action == "tap" && elapsed_ms < shows_at + MIN_RT_MS) {
        let new = State {
            early: s.early + 1,
            served_at: Some(elapsed_ms),
            lead_ms: EARLY_MS,
            ..s.clone()
        };
        return Ok(Step {
            state: new,
            answer: json!({"index": s.at, "result": "early", "lead_ms": EARLY_MS}),
            finished: false,
            pause_ms: 0,
        });
    }
    if action == "hold" && elapsed_ms < shows_at + p.display_ms - HOLD_SLACK_MS {
        return Err(refuse("too_soon", "The shape is still showing."));
    }
    let server_rt = elapsed_ms - shows_at;
    let result = judge(
        trial,
        mv,
        action,
        elapsed_ms - shows_at <= p.display_ms + LATE_MS,
    );
    // the phone's reaction (the network isn't in it), never quicker than a person can be nor
    // slower than the server saw; else the server's
    let used = match whole(mv.get("rt"), MIN_RT_MS, server_rt) {
        Some(rt) if result == "hit" => rt,
        _ => server_rt,
    };
    let done = s.at + 1 >= p.trials.len();
    let mut new = State {
        at: s.at + 1,
        served_at: if done { None } else { Some(elapsed_ms) },
        lead_ms: LEAD_MS,
        ..s.clone()
    };
    match result {
        "hit" => new.hits += 1,
        "miss" => new.misses += 1,
        "stop" => new.stops += 1,
        _ => new.commissions += 1,
    }
    new.log.push((elapsed_ms, result.into(), server_rt, used));
    let end = if done {
        Some("trials")
    } else if elapsed_ms >= limit_ms {
        Some("time")
    } else {
        None
    };
    new.finished = end.is_some();
    new.end = end.map(String::from);
    let mut said = json!({"index": s.at, "result": result,
                          "next": if end.is_some() { Value::Null } else { p.trial_view(s.at + 1) },
                          "lead_ms": LEAD_MS, "streak": streaks(&new.log).0});
    if let Some(end) = end {
        said["end"] = json!(end);
    }
    Ok(Step {
        finished: new.finished,
        state: new,
        answer: said,
        pause_ms: 0,
    })
}
