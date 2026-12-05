//! Pravilo za množinu iz gettext zaglavlja (`Plural-Forms: nplurals=3; plural=(n%10==1 && … ? 0 : …);`).
//!
//! Izraz je podskup jezika C koji gettext koristi: `n`, celi brojevi, `! * / % + - < > <= >= == != && || ?:` i
//! zagrade. Parsira se jednom pri učitavanju kataloga; pogrešan izraz → englesko pravilo (`n != 1`).

#[derive(Debug, Clone)]
enum Expr {
    N,
    Num(u64),
    Not(Box<Expr>),
    Bin(Op, Box<Expr>, Box<Expr>),
    Cond(Box<Expr>, Box<Expr>, Box<Expr>),
}

#[derive(Debug, Clone, Copy)]
enum Op {
    Mul, Div, Rem, Add, Sub, Lt, Gt, Le, Ge, Eq, Ne, And, Or,
}

/// Prevedeno pravilo: broj oblika i izraz koji bira oblik
#[derive(Debug, Clone)]
pub struct PluralRule {
    nplurals: usize,
    expr: Expr,
}

impl Default for PluralRule {
    /// engleski (i nemački, španski…): 1 → 0, ostalo → 1
    fn default() -> Self {
        PluralRule { nplurals: 2, expr: Expr::Bin(Op::Ne, Box::new(Expr::N), Box::new(Expr::Num(1))) }
    }
}

impl PluralRule {
    /// Iz vrednosti `Plural-Forms` ("nplurals=…; plural=…;"); None ako nije ispravno
    pub fn parse(spec: &str) -> Option<PluralRule> {
        let mut nplurals = None;
        let mut expr = None;
        for part in spec.split(';') {
            let Some((k, v)) = part.split_once('=') else { continue };
            match k.trim() {
                "nplurals" => nplurals = v.trim().parse::<usize>().ok().filter(|n| (1..=6).contains(n)),
                "plural" => {
                    // "plural=n==1 ? 0 : 1" — split_once je presekao kod prvog '=', ostatak je ceo izraz
                    let mut p = Parser { s: v.as_bytes(), i: 0 };
                    let e = p.cond()?;
                    p.ws();
                    if p.i != p.s.len() {
                        return None;
                    }
                    expr = Some(e);
                }
                _ => {}
            }
        }
        Some(PluralRule { nplurals: nplurals?, expr: expr? })
    }

    pub fn nplurals(&self) -> usize {
        self.nplurals
    }

    /// Indeks oblika za broj `n` (uvek < nplurals)
    pub fn index(&self, n: i64) -> usize {
        let v = eval(&self.expr, n.unsigned_abs());
        (v as usize).min(self.nplurals.saturating_sub(1))
    }
}

fn eval(e: &Expr, n: u64) -> u64 {
    match e {
        Expr::N => n,
        Expr::Num(v) => *v,
        Expr::Not(a) => u64::from(eval(a, n) == 0),
        Expr::Cond(c, a, b) => {
            if eval(c, n) != 0 {
                eval(a, n)
            } else {
                eval(b, n)
            }
        }
        Expr::Bin(op, a, b) => {
            let x = eval(a, n);
            // && i || ne računaju desnu stranu bez potrebe (kao u C-u)
            match op {
                Op::And => return u64::from(x != 0 && eval(b, n) != 0),
                Op::Or => return u64::from(x != 0 || eval(b, n) != 0),
                _ => {}
            }
            let y = eval(b, n);
            match op {
                Op::Mul => x.wrapping_mul(y),
                Op::Div => x.checked_div(y).unwrap_or(0),
                Op::Rem => x.checked_rem(y).unwrap_or(0),
                Op::Add => x.wrapping_add(y),
                Op::Sub => x.wrapping_sub(y),
                Op::Lt => u64::from(x < y),
                Op::Gt => u64::from(x > y),
                Op::Le => u64::from(x <= y),
                Op::Ge => u64::from(x >= y),
                Op::Eq => u64::from(x == y),
                Op::Ne => u64::from(x != y),
                Op::And | Op::Or => unreachable!(),
            }
        }
    }
}

struct Parser<'a> {
    s: &'a [u8],
    i: usize,
}

impl Parser<'_> {
    fn ws(&mut self) {
        while self.s.get(self.i).is_some_and(|c| c.is_ascii_whitespace()) {
            self.i += 1;
        }
    }

    fn eat(&mut self, tok: &str) -> bool {
        self.ws();
        if self.s[self.i..].starts_with(tok.as_bytes()) {
            // "<" ne sme da pojede "<=", "!" ne sme "!="
            let next = self.s.get(self.i + tok.len()).copied();
            if matches!(tok, "<" | ">" | "!" | "=") && next == Some(b'=') {
                return false;
            }
            self.i += tok.len();
            true
        } else {
            false
        }
    }

    fn cond(&mut self) -> Option<Expr> {
        let c = self.or()?;
        if self.eat("?") {
            let a = self.cond()?;
            if !self.eat(":") {
                return None;
            }
            let b = self.cond()?;
            return Some(Expr::Cond(Box::new(c), Box::new(a), Box::new(b)));
        }
        Some(c)
    }

    fn binary(&mut self, ops: &[(&str, Op)], next: fn(&mut Self) -> Option<Expr>) -> Option<Expr> {
        let mut left = next(self)?;
        'outer: loop {
            for (tok, op) in ops {
                if self.eat(tok) {
                    let right = next(self)?;
                    left = Expr::Bin(*op, Box::new(left), Box::new(right));
                    continue 'outer;
                }
            }
            return Some(left);
        }
    }

    fn or(&mut self) -> Option<Expr> {
        self.binary(&[("||", Op::Or)], Self::and)
    }
    fn and(&mut self) -> Option<Expr> {
        self.binary(&[("&&", Op::And)], Self::eq)
    }
    fn eq(&mut self) -> Option<Expr> {
        self.binary(&[("==", Op::Eq), ("!=", Op::Ne)], Self::rel)
    }
    fn rel(&mut self) -> Option<Expr> {
        self.binary(&[("<=", Op::Le), (">=", Op::Ge), ("<", Op::Lt), (">", Op::Gt)], Self::add)
    }
    fn add(&mut self) -> Option<Expr> {
        self.binary(&[("+", Op::Add), ("-", Op::Sub)], Self::mul)
    }
    fn mul(&mut self) -> Option<Expr> {
        self.binary(&[("*", Op::Mul), ("/", Op::Div), ("%", Op::Rem)], Self::unary)
    }

    fn unary(&mut self) -> Option<Expr> {
        if self.eat("!") {
            return Some(Expr::Not(Box::new(self.unary()?)));
        }
        if self.eat("(") {
            let e = self.cond()?;
            return self.eat(")").then_some(e);
        }
        self.ws();
        if self.eat("n") {
            return Some(Expr::N);
        }
        let start = self.i;
        while self.s.get(self.i).is_some_and(u8::is_ascii_digit) {
            self.i += 1;
        }
        std::str::from_utf8(&self.s[start..self.i]).ok()?.parse().ok().map(Expr::Num)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn forms(spec: &str, ns: &[i64]) -> Vec<usize> {
        let r = PluralRule::parse(spec).expect(spec);
        ns.iter().map(|&n| r.index(n)).collect()
    }

    #[test]
    fn known_rules() {
        let ns = [0, 1, 2, 4, 5, 11, 12, 14, 21, 22, 25, 101, 111, 112];
        // engleski, nemački, španski, portugalski
        assert_eq!(forms("nplurals=2; plural=(n != 1);", &ns), [1, 0, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1]);
        // francuski, brazilski portugalski: 0 i 1 su jednina
        assert_eq!(forms("nplurals=2; plural=(n > 1);", &ns), [0, 0, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1]);
        // srpski, ruski, ukrajinski
        let sr = "nplurals=3; plural=(n%10==1 && n%100!=11 ? 0 : n%10>=2 && n%10<=4 && (n%100<10 || n%100>=20) ? 1 : 2);";
        assert_eq!(forms(sr, &ns), [2, 0, 1, 1, 2, 2, 2, 2, 0, 1, 2, 0, 2, 2]);
        // poljski: 1 je poseban, 21 nije (za razliku od srpskog)
        let pl = "nplurals=3; plural=(n==1 ? 0 : n%10>=2 && n%10<=4 && (n%100<10 || n%100>=20) ? 1 : 2);";
        assert_eq!(forms(pl, &ns), [2, 0, 1, 1, 2, 2, 2, 2, 2, 1, 2, 2, 2, 2]);
        // slovenački (4 oblika), kineski (1)
        let sl = "nplurals=4; plural=(n%100==1 ? 0 : n%100==2 ? 1 : n%100==3 || n%100==4 ? 2 : 3);";
        assert_eq!(forms(sl, &[1, 2, 3, 5, 101, 102]), [0, 1, 2, 3, 0, 1]);
        assert_eq!(forms("nplurals=1; plural=0;", &[0, 1, 7]), [0, 0, 0]);
        // bez zagrada i razmaka, sa negacijom
        assert_eq!(forms("nplurals=2;plural=!(n==1);", &[1, 2]), [0, 1]);
    }

    #[test]
    fn invalid_rules_are_rejected_and_index_is_clamped() {
        for bad in ["", "nplurals=2;", "plural=n!=1;", "nplurals=2; plural=(n != 1;", "nplurals=2; plural=n ? 1;",
                    "nplurals=2; plural=n !== 1;", "nplurals=99; plural=0;", "nplurals=2; plural=x;"] {
            assert!(PluralRule::parse(bad).is_none(), "{bad}");
        }
        // izraz vraća veći broj od nplurals-1 → poslednji oblik; deljenje nulom ne ruši
        assert_eq!(forms("nplurals=2; plural=n*5;", &[0, 1, 3]), [0, 1, 1]);
        assert_eq!(forms("nplurals=2; plural=n/0 + n%0;", &[7]), [0]);
        assert_eq!(PluralRule::default().index(1), 0);
        assert_eq!(PluralRule::default().index(-3), 1);
    }
}
