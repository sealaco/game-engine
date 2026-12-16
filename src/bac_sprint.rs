//! Bac Sprint: as many quick school questions as possible before the clock runs out. A step game:
//! each answer is a move, and the next question comes with it. The same rules as La Promo's
//! `apps/api/app/games/bac_sprint/game.py` (tests/contract/bac_sprint.rs checks them against it).
//! Points (right answers less a penalty for each wrong one, against the pace) are the caller's:
//! `result` has the rights, the wrongs and each answer's time.
//!
//! The maths questions (derivatives, logs and exponents, equations, discriminants) are made by the
//! engine; the others read the caller's banks, `content`: `{elements: [[symbol, name, number,
//! common]], units: [[quantity, unit, base units or ""]], easy_capitals: [country names], vocab:
//! [[french, english]], false_friends: [[french, english, trap]], countries: [{name, capital,
//! continent, mena, quiz}]}`; a bank is needed only for a subject that is on. Or `content` is
//! `{questions: [{subject, key, prompt, options, answer}]}`: a day's questions made elsewhere,
//! played as they are.

use crate::game::{Game, Moved, Step, playing, refuse, round_half_even, whole};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const MIN_ANSWER_MS: i64 = 700; // the quickest a person reads and taps: the day has a question for each
const FAST_ANSWER_MS: i64 = 300; // an answer quicker than this is flagged for review (`timing`)
const LATE_MS: i64 = 1_500; // an answer this late after the clock still counts: the network
const RECENT: usize = 15; // a question isn't asked again within this many
const SUP: [(char, char); 12] = [
    ('0', '⁰'),
    ('1', '¹'),
    ('2', '²'),
    ('3', '³'),
    ('4', '⁴'),
    ('5', '⁵'),
    ('6', '⁶'),
    ('7', '⁷'),
    ('8', '⁸'),
    ('9', '⁹'),
    ('-', '⁻'),
    ('x', 'ˣ'),
];

#[derive(Deserialize)]
#[serde(default)]
pub struct Settings {
    pub time_limit_s: i64,
    pub math: bool,
    pub science: bool,
    pub geo: bool,
    pub vocab: bool,
    /// `easy`, `medium` or `hard`.
    pub level: String,
    /// Options a question.
    pub choices: usize,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            time_limit_s: 60,
            math: true,
            science: true,
            geo: true,
            vocab: false,
            level: "medium".into(),
            choices: 4,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Question {
    pub subject: String,
    pub key: String,
    pub prompt: String,
    pub options: Vec<String>,
    /// The right option's place.
    pub answer: usize,
}

/// La Promo's content (the questions) and the clock the answers are judged by.
#[derive(Serialize, Deserialize, Debug, PartialEq)]
pub struct Puzzle {
    pub questions: Vec<Question>,
    #[serde(default = "sixty")]
    pub time_limit_s: i64,
}

fn sixty() -> i64 {
    60
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Answered {
    pub index: usize,
    pub choice: usize,
    pub right: bool,
    /// Milliseconds from the question's serving to its answer.
    pub ms: i64,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct State {
    /// The question on screen (those before it are answered).
    pub at: usize,
    /// The clock when it was served.
    pub shown_ms: i64,
    pub log: Vec<Answered>,
    pub finished: bool,
}

// ---------------------------------------------------------------- the banks

#[derive(Deserialize, Default)]
struct Country {
    name: String,
    capital: String,
    continent: String,
    #[serde(default)]
    mena: bool,
    #[serde(default)]
    quiz: bool,
}

#[derive(Deserialize)]
struct Element(String, String, i64, bool);

#[derive(Deserialize)]
struct Unit(String, String, #[serde(default)] String);

#[derive(Deserialize)]
struct Pair(String, String);

#[derive(Deserialize)]
struct Friend(String, String, String);

#[derive(Deserialize, Default)]
#[serde(default)]
struct Banks {
    elements: Vec<Element>,
    units: Vec<Unit>,
    easy_capitals: Vec<String>,
    vocab: Vec<Pair>,
    false_friends: Vec<Friend>,
    countries: Vec<Country>,
}

/// A question as its generator makes it: the answer, the wrong answers (the classic traps first:
/// `traps` of them) and a key for the no-repeat window.
struct Q {
    subject: &'static str,
    key: String,
    prompt: String,
    answer: String,
    wrong: Vec<String>,
    traps: usize,
}

fn q(
    subject: &'static str,
    key: String,
    prompt: String,
    answer: String,
    wrong: Vec<String>,
    traps: usize,
) -> Q {
    Q {
        subject,
        key,
        prompt,
        answer,
        wrong,
        traps,
    }
}

fn sup(s: &str) -> String {
    s.chars()
        .map(|c| SUP.iter().find(|p| p.0 == c).map_or(c, |p| p.1))
        .collect()
}

fn supn(n: i64) -> String {
    sup(&n.to_string())
}

fn minus(s: &str) -> String {
    s.replace('-', "−")
}

/// a·xⁿ as text: 1x is x, x¹ is x, x⁰ is 1.
fn mono(a: i64, n: i64) -> String {
    if a == 0 {
        return "0".into();
    }
    if n == 0 {
        return a.to_string();
    }
    let coef = match a {
        1 => String::new(),
        -1 => "−".into(),
        _ => minus(&a.to_string()),
    };
    format!("{coef}x{}", if n == 1 { String::new() } else { supn(n) })
}

fn coef_x(a: i64) -> String {
    if a == 1 { "x".into() } else { format!("{a}x") }
}

fn num(n: i64) -> String {
    if n < 0 {
        format!("−{}", -n)
    } else {
        n.to_string()
    }
}

fn expo(a: i64) -> String {
    format!("e{}", sup(&coef_x(a)))
}

fn strs<const N: usize>(items: [&str; N]) -> Vec<String> {
    items.iter().map(|s| s.to_string()).collect()
}

// ---------------------------------------------------------------- maths

const BASIC: [(&str, &str, [&str; 4]); 6] = [
    ("ln x", "1/x", ["x", "eˣ", "−1/x²", "ln x / x"]),
    ("eˣ", "eˣ", ["x·eˣ⁻¹", "ln x", "1/x", "e"]),
    ("√x", "1/(2√x)", ["2√x", "1/√x", "√x/2", "−1/(2√x)"]),
    ("1/x", "−1/x²", ["1/x²", "ln x", "−1/x", "x"]),
    ("sin x", "cos x", ["−cos x", "−sin x", "tan x", "sin x"]),
    ("cos x", "−sin x", ["sin x", "cos x", "−cos x", "tan x"]),
];
const PRODUCT: [(&str, &str, [&str; 4]); 4] = [
    ("x·eˣ", "(x + 1)eˣ", ["eˣ", "x·eˣ", "(x − 1)eˣ", "x²eˣ"]),
    ("x·ln x", "ln x + 1", ["1/x", "ln x", "x/ln x", "ln x − 1"]),
    (
        "x·sin x",
        "sin x + x cos x",
        ["cos x", "x cos x", "sin x − x cos x", "−x sin x"],
    ),
    (
        "x²·eˣ",
        "(x² + 2x)eˣ",
        ["2x·eˣ", "x²eˣ", "(2x + 1)eˣ", "2x·eˣ⁻¹"],
    ),
];

fn derivative(rng: &mut Rng, lv: usize) -> Q {
    let kinds: &[&str] = match lv {
        0 => &["poly", "poly", "basic"],
        1 => &["poly", "trig", "exp", "basic", "ln"],
        _ => &["trig", "exp", "ln", "product", "chain"],
    };
    let kind = *rng.pick(kinds);
    let (f, ans, wrong): (String, String, Vec<String>) = match kind {
        "poly" => {
            let n = rng.between(2, if lv == 0 { 4 } else { 6 });
            let a = rng.between(1, if lv == 0 { 5 } else { 9 });
            (
                mono(a, n),
                mono(a * n, n - 1),
                vec![
                    mono(a * n, n),
                    mono(a, n - 1),
                    mono(a * (n - 1), n - 1),
                    mono(a * n, n + 1),
                    mono(a + n, n - 1),
                ],
            )
        }
        "basic" | "product" => {
            let table = if kind == "basic" {
                &BASIC[..]
            } else {
                &PRODUCT[..]
            };
            let (f, ans, wrong) = rng.pick(table);
            (
                f.to_string(),
                ans.to_string(),
                wrong.iter().map(|w| w.to_string()).collect(),
            )
        }
        "trig" => {
            let a = rng.between(2, 7);
            let ax = coef_x(a);
            if rng.unit() < 0.5 {
                (
                    format!("sin({ax})"),
                    format!("{a} cos({ax})"),
                    vec![
                        format!("cos({ax})"),
                        format!("−{a} cos({ax})"),
                        format!("{a} sin({ax})"),
                        format!("−cos({ax})/{a}"),
                    ],
                )
            } else {
                (
                    format!("cos({ax})"),
                    format!("−{a} sin({ax})"),
                    vec![
                        format!("{a} sin({ax})"),
                        format!("−sin({ax})"),
                        format!("sin({ax})/{a}"),
                        format!("−{a} cos({ax})"),
                    ],
                )
            }
        }
        "exp" => {
            let flip = lv == 2 && rng.unit() < 0.4;
            let a = rng.between(2, 6) * if flip { -1 } else { 1 };
            (
                expo(a),
                format!("{}{}", minus(&a.to_string()), expo(a)),
                vec![
                    expo(a),
                    format!("{}·{}", minus(&coef_x(a)), expo(a)),
                    format!("{}/{}", expo(a), minus(&a.to_string())),
                    format!("{}{}", minus(&(-a).to_string()), expo(a)),
                ],
            )
        }
        "ln" => {
            let (a, b) = (rng.between(2, 7), rng.between(1, 9));
            (
                format!("ln({a}x + {b})"),
                format!("{a}/({a}x + {b})"),
                vec![
                    format!("1/({a}x + {b})"),
                    format!("{a}·ln({a}x + {b})"),
                    format!("{b}/({a}x + {b})"),
                    format!("1/{a}x"),
                ],
            )
        }
        _ => {
            let (a, n) = (rng.between(2, 5), rng.between(2, 4));
            let less = if n - 1 == 1 {
                String::new()
            } else {
                supn(n - 1)
            };
            (
                format!("({a}x + 1){}", supn(n)),
                format!("{}({a}x + 1){less}", a * n),
                vec![
                    format!("{n}({a}x + 1){less}"),
                    format!("{a}({a}x + 1){}", supn(n)),
                    format!("{}({a}x + 1){}", a * n, supn(n)),
                    format!("{}({a}x + 1){less}", a + n),
                ],
            )
        }
    };
    q(
        "math",
        format!("d:{f}"),
        format!("Derivative of f(x) = {f}"),
        ans,
        wrong,
        2,
    )
}

fn logs_exp(rng: &mut Rng, lv: usize) -> Q {
    let (k, a, b) = (rng.between(2, 9), rng.between(2, 7), rng.between(2, 7));
    let p = k % 5 + 1;
    let mut opts: Vec<(String, String, Vec<String>)> = vec![
        (
            format!("ln(e{}) = ?", supn(k)),
            k.to_string(),
            vec![
                format!("e{}", supn(k)),
                (k + 1).to_string(),
                "1".into(),
                format!("{k}e"),
            ],
        ),
        (
            format!("e^(ln {k}) = ?"),
            k.to_string(),
            vec![
                format!("e{}", supn(k)),
                format!("ln {k}"),
                "1".into(),
                (k * 2).to_string(),
            ],
        ),
        (
            format!("log₁₀({}) = ?", 10_i64.pow(p as u32)),
            p.to_string(),
            vec![
                (p + 1).to_string(),
                (p - 1).to_string(),
                (10 * p).to_string(),
                "10".into(),
            ],
        ),
        (
            "ln 1 = ?".into(),
            "0".into(),
            strs(["1", "e", "−1", "not defined"]),
        ),
        (
            "e⁰ = ?".into(),
            "1".into(),
            strs(["0", "e", "−1", "not defined"]),
        ),
        (
            format!("ln {a} + ln {b} = ?"),
            format!("ln {}", a * b),
            vec![
                format!("ln {}", a + b),
                format!("ln {a} · ln {b}"),
                (a + b).to_string(),
                format!("ln({a}/{b})"),
            ],
        ),
        (
            format!("2{} × 2{} = ?", supn(a), supn(b)),
            format!("2{}", supn(a + b)),
            vec![
                format!("2{}", supn(a * b)),
                format!("4{}", supn(a + b)),
                format!("4{}", supn(a * b)),
                format!("2{}", supn((a - b).abs())),
            ],
        ),
        (
            format!("(x{}){} = ?", supn(a), supn(b)),
            format!("x{}", supn(a * b)),
            vec![
                format!("x{}", supn(a + b)),
                format!("x{}", supn(a.pow(b as u32))),
                format!("{b}x{}", supn(a)),
                format!("x{}", supn((a - b).abs())),
            ],
        ),
    ];
    if lv >= 1 {
        opts.push((
            format!("ln({a}{}) = ?", sup("x")),
            format!("x ln {a}"),
            vec![
                format!("{a} ln x"),
                format!("ln x · ln {a}"),
                format!("x + ln {a}"),
                format!("{a}x"),
            ],
        ));
        opts.push((
            format!("log₂({}) = ?", 2_i64.pow(k as u32)),
            k.to_string(),
            vec![
                (k + 1).to_string(),
                (k - 1).to_string(),
                2_i64.pow(k as u32 - 1).to_string(),
                (k * 2).to_string(),
            ],
        ));
        opts.push((
            format!("Solve eˣ = {k}"),
            format!("x = ln {k}"),
            vec![
                format!("x = e{}", supn(k)),
                format!("x = {k}/e"),
                format!("x = log₁₀ {k}"),
                format!("x = {k}e"),
            ],
        ));
    }
    if lv == 2 {
        opts.push((
            "ln(√e) = ?".into(),
            "1/2".into(),
            strs(["2", "√e", "e/2", "1"]),
        ));
        opts.push((
            "lim (x→+∞) of ln(x)/x".into(),
            "0".into(),
            strs(["+∞", "1", "e", "−∞"]),
        ));
        opts.push((
            "lim (x→+∞) of eˣ/x".into(),
            "+∞".into(),
            strs(["0", "1", "e", "−∞"]),
        ));
        opts.push((
            "lim (x→0) of sin(x)/x".into(),
            "1".into(),
            strs(["0", "+∞", "not defined", "π"]),
        ));
    }
    let (prompt, ans, wrong) = rng.pick(&opts).clone();
    q("math", format!("l:{prompt}"), prompt, ans, wrong, 0)
}

fn algebra(rng: &mut Rng, lv: usize) -> Q {
    let linear = rng.unit() < 0.5 || lv == 0;
    if linear {
        let x = rng.between(-9, 12);
        let a = rng.between(2, if lv == 0 { 6 } else { 12 });
        let b = rng.between(-15, 20);
        let c = a * x + b;
        let bs = if b < 0 {
            format!("− {}", -b)
        } else {
            format!("+ {b}")
        };
        let near = round_half_even((c + b) as f64 / a as f64);
        let wrong = [x + 1, x - 1, -x, x + 2, near]
            .iter()
            .filter(|&&w| w != x)
            .map(|&w| format!("x = {}", num(w)))
            .collect();
        return q(
            "math",
            format!("a:{a},{b},{c}"),
            format!("Solve {a}x {bs} = {}", num(c)),
            format!("x = {}", num(x)),
            wrong,
            0,
        );
    }
    let (a, b, c) = (rng.between(1, 4), rng.between(-8, 8), rng.between(-6, 6));
    let d = b * b - 4 * a * c;
    let term = |n: i64, s: &str| {
        if n == 0 {
            return String::new();
        }
        let digits = if n.abs() == 1 && !s.is_empty() {
            String::new()
        } else {
            n.abs().to_string()
        };
        format!("{}{digits}{s}", if n < 0 { " − " } else { " + " })
    };
    let poly = format!(
        "{}x²{}{}",
        if a == 1 { String::new() } else { a.to_string() },
        term(b, "x"),
        term(c, "")
    );
    let wrong = [
        b * b + 4 * a * c,
        d + 4,
        if d == 0 { d + 8 } else { -d },
        b * b - 2 * a * c,
        b - 4 * a * c,
    ]
    .iter()
    .map(|&w| num(w))
    .collect();
    q(
        "math",
        format!("D:{poly}"),
        format!("Discriminant Δ of {poly}"),
        num(d),
        wrong,
        0,
    )
}

// ---------------------------------------------------------------- science, capitals, words

fn science(rng: &mut Rng, lv: usize, banks: &Banks) -> Q {
    let elements = &banks.elements;
    let units = &banks.units;
    if rng.unit() < 0.55 {
        let pool: Vec<usize> = (0..elements.len())
            .filter(|&i| match lv {
                0 => elements[i].3,
                1 => elements[i].2 <= 36 || elements[i].3,
                _ => true,
            })
            .collect();
        let e = &elements[*rng.pick(&pool)];
        let others: Vec<&Element> = elements.iter().filter(|x| x.0 != e.0).collect();
        let mode = rng.between(0, if lv == 2 { 2 } else { 1 });
        if mode == 0 {
            // the same first letter first: the classic traps (Na, K, Ag, Au, Pb...)
            let first = |t: &str| t.chars().next();
            let mut near: Vec<String> = others
                .iter()
                .filter(|x| first(&x.0) == first(&e.1) || first(&x.0) == first(&e.0))
                .map(|x| x.0.clone())
                .collect();
            rng.shuffle(&mut near);
            let traps = near.len().min(2);
            let wrong = near
                .into_iter()
                .chain(others.iter().map(|x| x.0.clone()))
                .collect();
            return q(
                "science",
                format!("s:{}", e.0),
                format!("Chemical symbol of {}", e.1),
                e.0.clone(),
                wrong,
                traps,
            );
        }
        if mode == 1 {
            return q(
                "science",
                format!("n:{}", e.0),
                format!("Which element is {}?", e.0),
                e.1.clone(),
                others.iter().map(|x| x.1.clone()).collect(),
                0,
            );
        }
        let z = e.2;
        return q(
            "science",
            format!("z:{}", e.0),
            format!("Atomic number of {} ({})", e.1, e.0),
            z.to_string(),
            [z + 1, z - 1, z + 2, z * 2, z - 2]
                .iter()
                .filter(|&&w| w > 0)
                .map(|w| w.to_string())
                .collect(),
            0,
        );
    }
    let pool: Vec<&Unit> = if lv == 0 {
        units.iter().take(12).collect()
    } else {
        units.iter().collect()
    };
    let u = *rng.pick(&pool);
    if lv == 2 && !u.2.is_empty() && rng.unit() < 0.5 {
        let unit = u.1.split(" (").next().unwrap_or(&u.1);
        let forms = units
            .iter()
            .filter(|x| !x.2.is_empty() && x.2 != u.2)
            .map(|x| x.2.clone())
            .collect();
        return q(
            "science",
            format!("b:{}", u.1),
            format!("1 {unit} = ?"),
            u.2.clone(),
            forms,
            0,
        );
    }
    let rest: Vec<&&Unit> = pool.iter().filter(|x| x.1 != u.1).collect();
    if rng.unit() < 0.5 {
        q(
            "science",
            format!("u:{}", u.0),
            format!("SI unit of {}", u.0.to_lowercase()),
            u.1.clone(),
            rest.iter().map(|x| x.1.clone()).collect(),
            0,
        )
    } else {
        q(
            "science",
            format!("q:{}", u.1),
            format!("The {} measures…", u.1),
            u.0.clone(),
            rest.iter().map(|x| x.0.clone()).collect(),
            0,
        )
    }
}

fn geo(rng: &mut Rng, lv: usize, banks: &Banks) -> Q {
    let ok: Vec<&Country> = banks.countries.iter().filter(|c| c.quiz).collect();
    let easy = |c: &Country| banks.easy_capitals.contains(&c.name);
    let pool: Vec<&&Country> = ok
        .iter()
        .filter(|c| match lv {
            0 => easy(c),
            1 => easy(c) || c.mena || c.continent == "Europe" || c.continent == "Asia",
            _ => true,
        })
        .collect();
    let c = **rng.pick(&pool);
    let mut near: Vec<&Country> = ok
        .iter()
        .filter(|x| x.name != c.name && x.continent == c.continent)
        .copied()
        .collect();
    rng.shuffle(&mut near);
    let first15 = |items: Vec<String>| items.into_iter().take(15).collect::<Vec<_>>();
    if lv >= 1 && rng.unit() < 0.3 {
        let wrong = near
            .iter()
            .map(|x| x.name.clone())
            .chain(ok.iter().map(|x| x.name.clone()))
            .collect();
        return q(
            "geo",
            format!("g2:{}", c.name),
            format!("{} is the capital of…", c.capital),
            c.name.clone(),
            first15(wrong),
            0,
        );
    }
    let wrong = near
        .iter()
        .map(|x| x.capital.clone())
        .chain(ok.iter().map(|x| x.capital.clone()))
        .collect();
    q(
        "geo",
        format!("g:{}", c.name),
        format!("Capital of {}", c.name),
        c.capital.clone(),
        first15(wrong),
        0,
    )
}

fn vocab(rng: &mut Rng, lv: usize, banks: &Banks) -> Q {
    let words = &banks.vocab;
    if lv == 2 && !banks.false_friends.is_empty() && rng.unit() < 0.45 {
        let Friend(fr, en, trap) = rng.pick(&banks.false_friends);
        let wrong = std::iter::once(trap.clone())
            .chain(words.iter().map(|v| v.1.clone()))
            .collect();
        return q(
            "vocab",
            format!("f:{fr}"),
            format!("\"{fr}\" (French) means…"),
            en.clone(),
            wrong,
            1,
        );
    }
    let Pair(fr, en) = rng.pick(words);
    let others: Vec<&Pair> = words.iter().filter(|v| v.0 != *fr).collect();
    if rng.unit() < 0.5 {
        q(
            "vocab",
            format!("v:{fr}"),
            format!("\"{fr}\" in English"),
            en.clone(),
            others.iter().map(|v| v.1.clone()).collect(),
            0,
        )
    } else {
        q(
            "vocab",
            format!("w:{fr}"),
            format!("\"{en}\" in French"),
            fr.clone(),
            others.iter().map(|v| v.0.clone()).collect(),
            0,
        )
    }
}

#[derive(Clone, Copy)]
enum Gen {
    Derivative,
    LogsExp,
    Algebra,
    Science,
    Geo,
    Vocab,
}

fn generator(rng: &mut Rng, subject: &str) -> Gen {
    match subject {
        "math" => {
            let r = rng.unit();
            if r < 0.45 {
                Gen::Derivative
            } else if r < 0.8 {
                Gen::LogsExp
            } else {
                Gen::Algebra
            }
        }
        "science" => Gen::Science,
        "geo" => Gen::Geo,
        _ => Gen::Vocab,
    }
}

fn run(maker: Gen, rng: &mut Rng, lv: usize, banks: &Banks) -> Q {
    match maker {
        Gen::Derivative => derivative(rng, lv),
        Gen::LogsExp => logs_exp(rng, lv),
        Gen::Algebra => algebra(rng, lv),
        Gen::Science => science(rng, lv, banks),
        Gen::Geo => geo(rng, lv, banks),
        Gen::Vocab => vocab(rng, lv, banks),
    }
}

/// One question with `choices` options in a random order, the answer among them.
fn make_question(
    rng: &mut Rng,
    subjects: &[&str],
    lv: usize,
    choices: usize,
    banks: &Banks,
) -> Question {
    let subject = *rng.pick(subjects);
    let maker = generator(rng, subject);
    let q = run(maker, rng, lv, banks);
    let ans = q.answer.clone();
    let uniq = |items: &[String]| {
        let mut seen: Vec<String> = vec![];
        for w in items {
            if *w != ans && !seen.contains(w) {
                seen.push(w.clone());
            }
        }
        seen
    };
    let t = q.traps.min(q.wrong.len());
    let mut traps = uniq(&q.wrong[..t]);
    rng.shuffle(&mut traps);
    let mut rest: Vec<String> = uniq(&q.wrong[t..])
        .into_iter()
        .filter(|w| !traps.contains(w))
        .collect();
    rng.shuffle(&mut rest);
    let mut fin: Vec<String> = traps
        .into_iter()
        .chain(rest)
        .take(1usize.max(choices - 1))
        .collect();
    for _ in 0..40 {
        // too few wrong answers: borrow other questions' answers of the same kind
        if fin.len() >= choices - 1 {
            break;
        }
        let other = run(maker, rng, lv, banks).answer;
        if other != ans && !fin.contains(&other) {
            fin.push(other);
        }
    }
    let mut options: Vec<String> = std::iter::once(ans.clone()).chain(fin).collect();
    rng.shuffle(&mut options);
    Question {
        subject: q.subject.into(),
        key: q.key,
        prompt: q.prompt,
        answer: options.iter().position(|o| *o == ans).unwrap(),
        options,
    }
}

/// The sprint's questions: more than anyone answers in the time, none again within `RECENT`.
fn make_round(rng: &mut Rng, s: &Settings, banks: &Banks) -> Vec<Question> {
    let count = (s.time_limit_s * 1000 + MIN_ANSWER_MS - 1) / MIN_ANSWER_MS;
    let lv = ["easy", "medium", "hard"]
        .iter()
        .position(|l| *l == s.level)
        .unwrap();
    let mut subjects: Vec<&str> = [
        ("math", s.math),
        ("science", s.science),
        ("geo", s.geo),
        ("vocab", s.vocab),
    ]
    .iter()
    .filter(|p| p.1)
    .map(|p| p.0)
    .collect();
    if subjects.is_empty() {
        subjects.push("math");
    }
    let mut out: Vec<Question> = vec![];
    let mut recent: Vec<String> = vec![];
    for _ in 0..count {
        let mut question = make_question(rng, &subjects, lv, s.choices, banks);
        for _ in 1..12 {
            if !recent.contains(&question.key) {
                break;
            }
            question = make_question(rng, &subjects, lv, s.choices, banks);
        }
        recent.push(question.key.clone());
        if recent.len() > RECENT {
            recent.remove(0);
        }
        out.push(question);
    }
    out
}

fn answered_counts(s: &State) -> (usize, usize) {
    let right = s.log.iter().filter(|e| e.right).count();
    (right, s.log.len() - right)
}

fn question_view(p: &Puzzle, s: &State) -> Value {
    if s.finished || s.at >= p.questions.len() {
        return Value::Null;
    }
    let q = &p.questions[s.at];
    json!({"index": s.at, "subject": q.subject, "prompt": q.prompt, "options": q.options,
           "shown_ms": s.shown_ms})
}

fn played(p: &Puzzle, s: &State) -> Value {
    let (right, wrong) = answered_counts(s);
    let question = question_view(p, s);
    json!({"finished": question.is_null(), "question": question, "right": right, "wrong": wrong})
}

pub struct BacSprint;

impl Game for BacSprint {
    type Settings = Settings;
    type Puzzle = Puzzle;
    type State = State;

    /// Answers in under 300 ms: no one reads a question and taps that fast.
    fn timing(_p: &Puzzle, s: Option<&State>) -> Option<Value> {
        let quick: Vec<i64> = s.map_or(vec![], |s| {
            s.log
                .iter()
                .filter(|e| e.ms < FAST_ANSWER_MS)
                .map(|e| e.ms)
                .collect()
        });
        let fast = match quick.iter().min() {
            None => json!({}),
            Some(least) => json!({"quick_answers": format!(
                "{} in under {FAST_ANSWER_MS} ms (fastest {least} ms)", quick.len())}),
        };
        Some(json!({"min_time_ms": 0, "fast_play": fast}))
    }

    /// A player's own copy: each question's options in an order of their own (the right one
    /// follows), the questions in the day's order (everyone races the same sprint).
    fn copy(p: &Puzzle, seed: u64) -> Option<Puzzle> {
        let mut rng = Rng::new(seed);
        let questions = p
            .questions
            .iter()
            .map(|q| {
                let n = q.options.len();
                if n < 2 {
                    return q.clone();
                }
                let mut order: Vec<usize> = (0..n).collect();
                rng.shuffle(&mut order);
                Question {
                    options: order.iter().map(|&i| q.options[i].clone()).collect(),
                    answer: order.iter().position(|&old| old == q.answer).unwrap(),
                    ..q.clone()
                }
            })
            .collect();
        Some(Puzzle {
            questions,
            time_limit_s: p.time_limit_s,
        })
    }

    fn make(seed: u64, s: &Settings, content: &Value) -> Result<Puzzle, String> {
        if !(30..=180).contains(&s.time_limit_s)
            || !(2..=5).contains(&s.choices)
            || !["easy", "medium", "hard"].contains(&s.level.as_str())
        {
            return Err(
                "time_limit_s is 30 to 180, choices 2 to 5, level easy, medium or hard".into(),
            );
        }
        if let Some(day) = content.get("questions") {
            let questions: Vec<Question> = serde_json::from_value(day.clone())
                .map_err(|e| format!("bad `content.questions`: {e}"))?;
            let puzzle = Puzzle {
                questions,
                time_limit_s: s.time_limit_s,
            };
            return if Self::fits(&puzzle, None) {
                Ok(puzzle)
            } else {
                Err(
                    "bad `content.questions`: each needs its options and an answer among them"
                        .into(),
                )
            };
        }
        let banks: Banks = if content.is_null() {
            Banks::default()
        } else {
            serde_json::from_value(content.clone()).map_err(|e| format!("bad `content`: {e}"))?
        };
        let lacking = |on: bool, name: &str, has: bool| {
            (on && !has).then(|| format!("content needs `{name}`"))
        };
        let missing = [
            lacking(
                s.science,
                "elements and units",
                !banks.elements.is_empty() && !banks.units.is_empty(),
            ),
            lacking(s.geo, "countries", banks.countries.iter().any(|c| c.quiz)),
            lacking(s.vocab, "vocab", !banks.vocab.is_empty()),
        ];
        if let Some(why) = missing.into_iter().flatten().next() {
            return Err(why);
        }
        Ok(Puzzle {
            questions: make_round(&mut Rng::new(seed), s, &banks),
            time_limit_s: s.time_limit_s,
        })
    }

    fn fits(p: &Puzzle, state: Option<&State>) -> bool {
        !p.questions.is_empty()
            && p.time_limit_s > 0
            && p.questions
                .iter()
                .all(|q| q.options.len() >= 2 && q.answer < q.options.len())
            && state.is_none_or(|s| {
                (s.at < p.questions.len() || s.finished)
                    && s.log.iter().all(|e| {
                        e.index < p.questions.len() && e.choice < p.questions[e.index].options.len()
                    })
            })
    }

    /// The first question, served as the game starts (the clock's 0).
    fn start(_p: &Puzzle) -> State {
        State {
            at: 0,
            shown_ms: 0,
            log: vec![],
            finished: false,
        }
    }

    /// The question on screen (none at the end), the rights and wrongs so far.
    fn view(p: &Puzzle, s: &State) -> Value {
        played(p, s)
    }

    /// `{index, choice}` for the question on screen (another `index` is refused, `wrong_question`,
    /// so a move sent twice never answers the next). The answer says what was `right` and the
    /// `correct_choice`, with the next question. An answer more than 1.5 s past the clock isn't
    /// counted: the sprint is over (`time_up`).
    fn step(
        p: &Puzzle,
        s: &State,
        mv: &Value,
        elapsed_ms: i64,
        _args: &Value,
    ) -> Option<Moved<State>> {
        Some(answer(p, s, mv, elapsed_ms))
    }

    /// The `right` and `wrong` answers, the `questions` in all and every answer with its time.
    fn result(p: &Puzzle, s: &State) -> Value {
        let (right, wrong) = answered_counts(s);
        json!({"right": right, "wrong": wrong, "answered": s.log.len(),
               "questions": p.questions.len(), "log": s.log})
    }

    /// The questions answered, each with its answer and the player's.
    fn reveal(p: &Puzzle, s: &State) -> Value {
        let questions: Vec<Value> = s
            .log
            .iter()
            .map(|e| {
                let q = &p.questions[e.index];
                json!({"prompt": q.prompt, "answer": q.options[q.answer], "given": q.options[e.choice],
                       "right": e.right})
            })
            .collect();
        json!({"questions": questions})
    }
}

fn answer(p: &Puzzle, s: &State, mv: &Value, elapsed_ms: i64) -> Moved<State> {
    playing(s.finished)?;
    if mv.get("index").and_then(Value::as_i64) != Some(s.at as i64) {
        return Err(refuse(
            "wrong_question",
            "That isn't the question on screen.",
        ));
    }
    if elapsed_ms > p.time_limit_s * 1000 + LATE_MS {
        let over = State {
            finished: true,
            ..s.clone()
        };
        let mut said = played(p, &over);
        said["time_up"] = json!(true);
        return Ok(Step {
            state: over,
            answer: said,
            finished: true,
            pause_ms: 0,
        });
    }
    let q = &p.questions[s.at];
    let choice = whole(mv.get("choice"), 0, q.options.len() as i64 - 1)
        .ok_or_else(|| refuse("invalid_move", "Pick one of the answers."))?
        as usize;
    let right = choice == q.answer;
    let mut new = s.clone();
    new.log.push(Answered {
        index: s.at,
        choice,
        right,
        ms: (elapsed_ms - s.shown_ms).max(0),
    });
    new.at = s.at + 1;
    new.shown_ms = elapsed_ms;
    new.finished = new.at >= p.questions.len();
    let mut said = played(p, &new);
    said["answered"] = json!({"index": s.at, "right": right, "correct_choice": q.answer});
    Ok(Step {
        finished: new.finished,
        state: new,
        answer: said,
        pause_ms: 0,
    })
}
