//! Make 24: reach the target from four numbers with + − × ÷, each number once; no step below 0,
//! no division by 0, every step a whole number unless fractions are on. Ways are counted on a
//! canonical form (the same terms or factors in another order or grouping are one way), and the
//! plainest is written out. The same rules as the server's `apps/api/app/games/make_24/solver.py`
//! (tests/parity.rs checks them against it).

use crate::rng::Rng;
use serde::Serialize;
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

pub const OPS: [char; 4] = ['+', '-', '*', '/'];
const SIGNS: [&str; 4] = ["+", "−", "×", "÷"];
pub const MAX_ANSWER_LENGTH: usize = 100;
const TRIES: usize = 1_000; // draws one puzzle may take
const ANY_AFTER: usize = 300; // after these, a puzzle takes any difficulty

// ---------------------------------------------------------------- exact numbers

fn gcd(a: i128, b: i128) -> i128 {
    if b == 0 { a.abs() } else { gcd(b, a % b) }
}

/// An exact fraction in lowest terms, the denominator above 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Q {
    pub n: i128,
    pub d: i128,
}

impl Q {
    pub fn int(n: i128) -> Q {
        Q { n, d: 1 }
    }

    fn new(n: i128, d: i128) -> Q {
        let g = gcd(n, d).max(1);
        let s = if d < 0 { -1 } else { 1 };
        Q {
            n: s * n / g,
            d: s * d / g,
        }
    }

    pub fn is_whole(self) -> bool {
        self.d == 1
    }

    fn add(self, o: Q) -> Q {
        Q::new(self.n * o.d + o.n * self.d, self.d * o.d)
    }

    fn sub(self, o: Q) -> Q {
        Q::new(self.n * o.d - o.n * self.d, self.d * o.d)
    }

    fn mul(self, o: Q) -> Q {
        Q::new(self.n * o.n, self.d * o.d)
    }

    fn div(self, o: Q) -> Q {
        Q::new(self.n * o.d, self.d * o.n)
    }

    /// As words show it: `3`, or `8/3`.
    pub fn show(self) -> String {
        if self.d == 1 {
            self.n.to_string()
        } else {
            format!("{}/{}", self.n, self.d)
        }
    }
}

impl Ord for Q {
    fn cmp(&self, o: &Q) -> Ordering {
        (self.n * o.d).cmp(&(o.n * self.d))
    }
}

impl PartialOrd for Q {
    fn partial_cmp(&self, o: &Q) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}

impl Serialize for Q {
    /// A whole number, else its fraction as text (`"8/3"`).
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        if self.d == 1 {
            s.serialize_i64(self.n as i64)
        } else {
            s.serialize_str(&self.show())
        }
    }
}

/// What a day's puzzles are solved with: the target, the operations on, and fractions.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Rules {
    pub target: i64,
    /// On or off for each of `OPS`.
    pub ops: [bool; 4],
    pub fractions: bool,
}

impl Rules {
    pub fn of(target: i64, ops: &[char], fractions: bool) -> Rules {
        Rules {
            target,
            ops: OPS.map(|o| ops.contains(&o)),
            fractions,
        }
    }

    fn on(&self) -> impl Iterator<Item = usize> + '_ {
        (0..4).filter(|&i| self.ops[i])
    }
}

/// `a / b` (`b` not 0): exact with fractions, else only when it is whole.
fn ratio(a: Q, b: Q, fractions: bool) -> Option<Q> {
    let q = a.div(b);
    (fractions || q.is_whole()).then_some(q)
}

/// `a op b` by the rules, or None when the step isn't allowed.
fn apply(op: usize, a: Q, b: Q, fractions: bool) -> Option<Q> {
    match op {
        0 => Some(a.add(b)),
        1 => (a >= b).then(|| a.sub(b)),
        2 => Some(a.mul(b)),
        _ => {
            if b.n == 0 {
                None
            } else {
                ratio(a, b, fractions)
            }
        }
    }
}

/// A step that changes nothing: adding or taking away 0, multiplying or dividing by 1.
fn is_trivial(op: usize, a: Q, b: Q) -> bool {
    let (zero, one) = (Q::int(0), Q::int(1));
    match op {
        0 => a == zero || b == zero,
        1 => b == zero,
        2 => a == one || b == one,
        _ => b == one,
    }
}

// ---------------------------------------------------------------- the canonical forms

/// A combination's canonical key: a product's factors and divisors, a sum's terms added and taken
/// away (each sorted), or a number. The order is the server's ("*" < "+" < "n").
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum Key {
    Product(Vec<Key>, Vec<Key>),
    Sum(Vec<Key>, Vec<Key>),
    Number(i64),
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Number,
    Sum,
    Product,
}

/// One combination of numbers, with its plainest writing found so far.
struct Form {
    key: Rc<Key>,
    kind: Kind,
    plus: Vec<Key>,
    minus: Vec<Key>,
    value: Q,
    text: String,
    whole: bool,
    peak: Q,
    last: Option<i64>,
    trivial: u32,
    first_trivial: bool,
}

impl Form {
    fn number(n: i64) -> Form {
        Form {
            key: Rc::new(Key::Number(n)),
            kind: Kind::Number,
            plus: vec![],
            minus: vec![],
            value: Q::int(n as i128),
            text: n.to_string(),
            whole: true,
            peak: Q::int(n as i128),
            last: Some(n),
            trivial: 0,
            first_trivial: false,
        }
    }

    /// Plainest first: whole numbers on the way; a number joined last; a first step that changes
    /// something; the fewest trivial steps; the smallest numbers; the shortest writing.
    fn plainness(&self) -> (bool, bool, bool, u32, Q, usize, &str) {
        (
            !self.whole,
            self.last.is_none(),
            self.first_trivial,
            self.trivial,
            self.peak,
            self.text.len(),
            &self.text,
        )
    }
}

/// `form`'s text as a side of `op`, in parentheses where it would otherwise be worked out in
/// another order.
fn wrap(form: &Form, op: usize, right: bool) -> String {
    let needed = match form.kind {
        Kind::Sum => right || op >= 2,
        Kind::Product => right && op >= 2,
        Kind::Number => false,
    };
    if needed {
        format!("({})", form.text)
    } else {
        form.text.clone()
    }
}

/// `x op y` (`value`); a sum of sums, or a product of products, lists all their terms.
fn join(x: &Form, op: usize, y: &Form, value: Q) -> Form {
    let kind = if op < 2 { Kind::Sum } else { Kind::Product };
    let sides = |f: &Form| {
        if f.kind == kind {
            (f.plus.clone(), f.minus.clone())
        } else {
            (vec![(*f.key).clone()], vec![])
        }
    };
    let ((xp, xm), (yp, ym)) = (sides(x), sides(y));
    let (mut plus, mut minus) = if op == 0 || op == 2 {
        ([xp, yp].concat(), [xm, ym].concat())
    } else {
        ([xp, ym].concat(), [xm, yp].concat())
    };
    plus.sort();
    minus.sort();
    let key = if kind == Kind::Sum {
        Key::Sum(plus.clone(), minus.clone())
    } else {
        Key::Product(plus.clone(), minus.clone())
    };
    let trivial = is_trivial(op, x.value, y.value);
    let first_trivial = if x.kind != Kind::Number {
        x.first_trivial
    } else if y.kind != Kind::Number {
        y.first_trivial
    } else {
        trivial
    };
    Form {
        key: Rc::new(key),
        kind,
        plus,
        minus,
        value,
        text: format!("{}{}{}", wrap(x, op, false), OPS[op], wrap(y, op, true)),
        whole: x.whole && y.whole && value.is_whole(),
        peak: x.peak.max(y.peak).max(value),
        last: if x.kind == Kind::Number {
            x.last
        } else if y.kind == Kind::Number {
            y.last
        } else {
            None
        },
        trivial: x.trivial + y.trivial + trivial as u32,
        first_trivial,
    }
}

type Forms = HashMap<Rc<Key>, Rc<Form>>;

/// Add `form`, keeping the plainest writing of each key.
fn keep(found: &mut Forms, form: Form) {
    match found.get(&form.key) {
        Some(known) if form.plainness() >= known.plainness() => {}
        _ => {
            found.insert(form.key.clone(), Rc::new(form));
        }
    }
}

type Split = (Vec<i64>, Vec<i64>);

/// Every way to share sorted `numbers` between a left and a right side, neither empty.
fn splits(numbers: &[i64]) -> Vec<Split> {
    let n = numbers.len();
    let mut out: Vec<Split> = (1..(1u32 << n) - 1)
        .map(|mask| {
            let side = |on: bool| {
                (0..n)
                    .filter(|&i| (mask >> i & 1 == 1) == on)
                    .map(|i| numbers[i])
                    .collect()
            };
            (side(true), side(false))
        })
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();
    out.sort();
    out
}

/// The solver for one set of rules, remembering the values and forms of the pairs and threes.
pub struct Solver {
    rules: Rules,
    values: HashMap<Vec<i64>, Rc<HashSet<Q>>>,
    forms: HashMap<(Vec<i64>, Q), Rc<Forms>>,
}

/// A set of numbers that reaches the target: how many ways, the plainest shown, and the number
/// its last step joins (None when it joins two pairs).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Solved {
    pub ways: usize,
    pub answer: String,
    pub last: Option<i64>,
}

impl Solver {
    pub fn new(rules: Rules) -> Self {
        Solver {
            rules,
            values: HashMap::new(),
            forms: HashMap::new(),
        }
    }

    /// Every value sorted `numbers` make by the rules.
    fn values(&mut self, numbers: &[i64]) -> Rc<HashSet<Q>> {
        if let Some(v) = self.values.get(numbers) {
            return v.clone();
        }
        let mut out = HashSet::new();
        if numbers.len() == 1 {
            out.insert(Q::int(numbers[0] as i128));
        } else {
            for (left, right) in splits(numbers) {
                let rights = self.values(&right);
                for &x in self.values(&left).iter() {
                    for &y in rights.iter() {
                        for op in self.rules.on() {
                            if let Some(v) = apply(op, x, y, self.rules.fractions) {
                                out.insert(v);
                            }
                        }
                    }
                }
            }
        }
        let out = Rc::new(out);
        self.values.insert(numbers.to_vec(), out.clone());
        out
    }

    /// The `y` among `ys` with `x op y == value` by the rules.
    fn rights(&self, op: usize, x: Q, value: Q, ys: &HashSet<Q>) -> Vec<Q> {
        let f = self.rules.fractions;
        let found: Vec<Q> = match op {
            0 => vec![value.sub(x)],
            1 => vec![x.sub(value)],
            2 if x.n == 0 => ys.iter().copied().collect(),
            2 => ratio(value, x, f).into_iter().collect(),
            _ if value.n == 0 => {
                if x.n == 0 {
                    ys.iter().copied().collect()
                } else {
                    vec![]
                }
            }
            _ => ratio(x, value, f).into_iter().collect(),
        };
        found
            .into_iter()
            .filter(|y| ys.contains(y) && apply(op, x, *y, f) == Some(value))
            .collect()
    }

    /// The `x` among `xs` with `x op y == value` by the rules.
    fn lefts(&self, op: usize, y: Q, value: Q, xs: &HashSet<Q>) -> Vec<Q> {
        let f = self.rules.fractions;
        let found: Vec<Q> = match op {
            0 => vec![value.sub(y)],
            1 => vec![value.add(y)],
            2 if y.n == 0 => xs.iter().copied().collect(),
            2 => ratio(value, y, f).into_iter().collect(),
            _ if y.n == 0 => vec![],
            _ => vec![value.mul(y)],
        };
        found
            .into_iter()
            .filter(|x| xs.contains(x) && apply(op, *x, y, f) == Some(value))
            .collect()
    }

    /// Every combination of all of sorted `numbers` that makes `value`, by key.
    fn combine(&mut self, numbers: &[i64], value: Q) -> Forms {
        let mut found = Forms::new();
        if numbers.len() == 1 {
            let form = Form::number(numbers[0]);
            if form.value == value {
                found.insert(form.key.clone(), Rc::new(form));
            }
            return found;
        }
        for (left, right) in splits(numbers) {
            let (xs, ys) = (self.values(&left), self.values(&right));
            for op in self.rules.on().collect::<Vec<_>>() {
                let pairs: Vec<(Q, Q)> = if xs.len() <= ys.len() {
                    xs.iter()
                        .flat_map(|&x| {
                            self.rights(op, x, value, &ys)
                                .into_iter()
                                .map(move |y| (x, y))
                        })
                        .collect()
                } else {
                    ys.iter()
                        .flat_map(|&y| {
                            self.lefts(op, y, value, &xs)
                                .into_iter()
                                .map(move |x| (x, y))
                        })
                        .collect()
                };
                for (x, y) in pairs {
                    let (x_forms, y_forms) = (self.forms_of(&left, x), self.forms_of(&right, y));
                    for xf in x_forms.values() {
                        for yf in y_forms.values() {
                            keep(&mut found, join(xf, op, yf, value));
                        }
                    }
                }
            }
        }
        found
    }

    fn forms_of(&mut self, numbers: &[i64], value: Q) -> Rc<Forms> {
        let k = (numbers.to_vec(), value);
        if let Some(f) = self.forms.get(&k) {
            return f.clone();
        }
        let f = Rc::new(self.combine(numbers, value));
        self.forms.insert(k, f.clone());
        f
    }

    /// How `numbers` reach the target by the rules, or None when they can't.
    pub fn solve(&mut self, numbers: &[i64]) -> Option<Solved> {
        if !self.rules.ops.contains(&true) {
            return None;
        }
        let mut sorted = numbers.to_vec();
        sorted.sort();
        let found = self.combine(&sorted, Q::int(self.rules.target as i128));
        let shown = found
            .values()
            .min_by(|a, b| a.plainness().cmp(&b.plainness()))?;
        Some(Solved {
            ways: found.len(),
            answer: shown.text.clone(),
            last: shown.last,
        })
    }
}

/// 6 ways or more: easy; 3 to 5: medium; 1 or 2: hard.
pub fn difficulty(ways: usize) -> &'static str {
    if ways >= 6 {
        "easy"
    } else if ways >= 3 {
        "medium"
    } else {
        "hard"
    }
}

// ---------------------------------------------------------------- a player's answer

/// An answer the rules refuse: a code and a few words a player can act on.
#[derive(Debug, PartialEq, Serialize)]
pub struct AnswerError {
    pub code: &'static str,
    pub message: String,
}

fn refuse(code: &'static str, message: impl Into<String>) -> AnswerError {
    AnswerError {
        code,
        message: message.into(),
    }
}

/// A parsed answer: a number (None when too big to be one of the puzzle's), or a sign with what it
/// joins.
enum Tree {
    Num(Option<i64>),
    Op(usize, Box<Tree>, Box<Tree>),
}

struct Parser {
    tokens: Vec<String>,
    pos: usize,
}

impl Parser {
    fn take(&mut self, wanted: &[&str]) -> Option<String> {
        let t = self.tokens.get(self.pos)?;
        if wanted.contains(&t.as_str()) {
            self.pos += 1;
            Some(t.clone())
        } else {
            None
        }
    }

    fn sum(&mut self) -> Option<Tree> {
        let mut tree = self.product()?;
        while let Some(op) = self.take(&["+", "-"]) {
            let i = if op == "+" { 0 } else { 1 };
            tree = Tree::Op(i, Box::new(tree), Box::new(self.product()?));
        }
        Some(tree)
    }

    fn product(&mut self) -> Option<Tree> {
        let mut tree = self.atom()?;
        while let Some(op) = self.take(&["*", "/"]) {
            let i = if op == "*" { 2 } else { 3 };
            tree = Tree::Op(i, Box::new(tree), Box::new(self.atom()?));
        }
        Some(tree)
    }

    fn atom(&mut self) -> Option<Tree> {
        if self.take(&["("]).is_some() {
            let tree = self.sum()?;
            self.take(&[")"])?;
            return Some(tree);
        }
        let t = self.tokens.get(self.pos)?;
        if !t.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        self.pos += 1;
        Some(Tree::Num(t.parse().ok()))
    }
}

/// The text (no spaces) as its tree; None when it isn't a sum we can read.
fn parse(text: &str) -> Option<Tree> {
    if !text
        .chars()
        .all(|c| c.is_ascii_digit() || "+-*/()".contains(c))
    {
        return None;
    }
    let mut tokens: Vec<String> = vec![];
    for c in text.chars() {
        match tokens.last_mut() {
            Some(t) if c.is_ascii_digit() && t.bytes().all(|b| b.is_ascii_digit()) => t.push(c),
            _ => tokens.push(c.to_string()),
        }
    }
    let mut p = Parser { tokens, pos: 0 };
    let tree = p.sum()?;
    (p.pos == p.tokens.len()).then_some(tree)
}

fn leaves(t: &Tree, out: &mut Vec<Option<i64>>) {
    match t {
        Tree::Num(n) => out.push(*n),
        Tree::Op(_, a, b) => {
            leaves(a, out);
            leaves(b, out);
        }
    }
}

/// One step of an answer, in the order it is worked out.
#[derive(Debug, PartialEq, Serialize)]
pub struct Step {
    pub a: Q,
    pub op: char,
    pub b: Q,
    pub result: Q,
}

fn steps(t: &Tree, rules: &Rules, out: &mut Vec<Step>) -> Result<Q, AnswerError> {
    let (op, l, r) = match t {
        Tree::Num(n) => return Ok(Q::int(n.unwrap_or(0) as i128)),
        Tree::Op(op, l, r) => (*op, l, r),
    };
    let (a, b) = (steps(l, rules, out)?, steps(r, rules, out)?);
    if !rules.ops[op] {
        return Err(refuse(
            "operation_off",
            format!("{} isn't one of today's signs.", SIGNS[op]),
        ));
    }
    if op == 1 && a < b {
        return Err(refuse(
            "negative_step",
            format!("{} − {} goes below 0.", a.show(), b.show()),
        ));
    }
    if op == 3 && b.n == 0 {
        return Err(refuse("divide_by_zero", "You can't divide by 0."));
    }
    let value = match op {
        0 => a.add(b),
        1 => a.sub(b),
        2 => a.mul(b),
        _ => a.div(b),
    };
    if !rules.fractions && !value.is_whole() {
        return Err(refuse(
            "fraction_step",
            format!(
                "{} {} {} isn't a whole number: no fractions today.",
                a.show(),
                SIGNS[op],
                b.show()
            ),
        ));
    }
    out.push(Step {
        a,
        op: OPS[op],
        b,
        result: value,
    });
    Ok(value)
}

/// The steps of an answer that uses each of the puzzle's numbers once and reaches the target by
/// the rules; why not otherwise.
pub fn check(answer: &str, numbers: &[i64], rules: &Rules) -> Result<Vec<Step>, AnswerError> {
    if answer.trim().is_empty() || answer.chars().count() > MAX_ANSWER_LENGTH {
        return Err(refuse(
            "invalid_answer",
            "Send the sum that makes the target.",
        ));
    }
    let text: String = answer.split_whitespace().collect();
    let tree =
        parse(&text).ok_or_else(|| refuse("invalid_answer", "That isn't a sum we can read."))?;
    let mut used = vec![];
    leaves(&tree, &mut used);
    let mut want: Vec<Option<i64>> = numbers.iter().map(|&n| Some(n)).collect();
    used.sort();
    want.sort();
    if used != want {
        return Err(refuse(
            "invalid_answer",
            "Use each of the four numbers once.",
        ));
    }
    let mut done = vec![];
    let value = steps(&tree, rules, &mut done)?;
    if value != Q::int(rules.target as i128) {
        return Err(refuse(
            "not_target",
            format!("That makes {}, not {}.", value.show(), rules.target),
        ));
    }
    Ok(done)
}

// ---------------------------------------------------------------- levels

/// One puzzle of a level.
#[derive(Debug, PartialEq, Serialize)]
pub struct Puzzle {
    pub numbers: Vec<i64>,
    pub difficulty: &'static str,
    pub ways: usize,
    /// The plainest way.
    pub answer: String,
    /// The number the answer joins last (the "Last number" hint), None when it joins two pairs.
    pub last: Option<i64>,
}

/// A puzzle of the difficulty `wanted` not `taken` yet (any difficulty after `ANY_AFTER` draws);
/// None when the draws run out.
pub fn find(
    rng: &mut Rng,
    solver: &mut Solver,
    low: i64,
    high: i64,
    wanted: &str,
    taken: &[Vec<i64>],
) -> Option<Puzzle> {
    for tries in 1..=TRIES {
        let mut numbers: Vec<i64> = (0..4)
            .map(|_| low + rng.below((high - low + 1) as usize) as i64)
            .collect();
        numbers.sort();
        if taken.contains(&numbers) {
            continue;
        }
        let Some(found) = solver.solve(&numbers) else {
            continue;
        };
        let level = difficulty(found.ways);
        if level == wanted || tries > ANY_AFTER {
            return Some(Puzzle {
                numbers,
                difficulty: level,
                ways: found.ways,
                answer: found.answer,
                last: found.last,
            });
        }
    }
    None
}

/// A set: a puzzle for each difficulty wanted, no set of numbers twice; shorter when one runs out.
pub fn make_set(rng: &mut Rng, rules: Rules, low: i64, high: i64, wanted: &[&str]) -> Vec<Puzzle> {
    let mut solver = Solver::new(rules);
    let mut puzzles: Vec<Puzzle> = vec![];
    for w in wanted {
        let taken: Vec<Vec<i64>> = puzzles.iter().map(|p| p.numbers.clone()).collect();
        match find(rng, &mut solver, low, high, w, &taken) {
            Some(p) => puzzles.push(p),
            None => break,
        }
    }
    puzzles
}

/// A level: five puzzles to reach `target` by the rules.
#[derive(Debug, PartialEq, Serialize)]
pub struct Level {
    pub target: i64,
    pub ops: Vec<char>,
    pub fractions: bool,
    pub puzzles: Vec<Puzzle>,
    pub par_s: u32,
}

/// A level's (numbers up to, fractions, difficulties of its five puzzles, par seconds).
fn level_row(level: u32) -> (i64, bool, [&'static str; 5], u32) {
    const E: &str = "easy";
    const M: &str = "medium";
    const H: &str = "hard";
    match level {
        0..=8 => (9, false, [E, E, E, E, E], 75),
        9..=18 => (10, false, [E, E, M, M, M], 100),
        19..=30 => (13, false, [M, M, M, H, H], 140),
        31..=42 => (13, false, [M, H, H, H, H], 180),
        _ => (13, true, [H, H, H, H, H], 220),
    }
}

fn make(rng: &mut Rng, like: u32) -> Level {
    let (high, fractions, wanted, par_s) = level_row(like);
    let rules = Rules::of(24, &OPS, fractions);
    Level {
        target: 24,
        ops: OPS.to_vec(),
        fractions,
        puzzles: make_set(rng, rules, 1, high, &wanted),
        par_s,
    }
}

pub fn level(level: u32) -> Level {
    make(&mut Rng::for_level("make_24", level), level)
}

/// The daily set (days since 1970) as hard as level `like`.
pub fn daily(day: u32, like: u32) -> Level {
    make(&mut Rng::for_level("make_24.daily", day), like)
}

/// Stars for a set solved in `ms`: as Half & Half's.
pub fn stars(par_s: u32, ms: u64) -> u8 {
    crate::half_half::stars(par_s, ms)
}
