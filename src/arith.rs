//! Exact fractions for the number games' checks (Nerdle, Equation): La Promo's Python uses
//! `Fraction`, so `7/2*2` is exactly 7. Whole numbers stay far inside an `i128` here (guesses are
//! 10 characters at most).

fn gcd(a: i128, b: i128) -> i128 {
    if b == 0 { a.abs() } else { gcd(b, a % b) }
}

/// An exact fraction in lowest terms, the denominator above 0.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Frac {
    pub n: i128,
    pub d: i128,
}

impl Frac {
    pub fn new(n: i128, d: i128) -> Frac {
        let g = gcd(n, d).max(1);
        let s = if d < 0 { -1 } else { 1 };
        Frac {
            n: s * n / g,
            d: s * d / g,
        }
    }

    pub fn int(n: i128) -> Frac {
        Frac { n, d: 1 }
    }

    pub fn add(self, o: Frac) -> Frac {
        Frac::new(self.n * o.d + o.n * self.d, self.d * o.d)
    }

    pub fn sub(self, o: Frac) -> Frac {
        Frac::new(self.n * o.d - o.n * self.d, self.d * o.d)
    }

    pub fn mul(self, o: Frac) -> Frac {
        Frac::new(self.n * o.n, self.d * o.d)
    }

    /// None for a division by zero.
    pub fn div(self, o: Frac) -> Option<Frac> {
        (o.n != 0).then(|| Frac::new(self.n * o.d, self.d * o.n))
    }

    pub fn to_f64(self) -> f64 {
        self.n as f64 / self.d as f64
    }
}
