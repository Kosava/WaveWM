// crates/wm-core/src/runner/calc.rs

//! Mali kalkulator za runner: `= 15*1.2`, `(3+4)^2`, `sqrt(2)`, `20% od 150`… Decimalni zarez i
//! tačka su isti, `×`/`÷`/`x` između brojeva rade kao množenje/dijeljenje.

#[derive(Debug, Clone, PartialEq)]
enum Tok { Num(f64), Op(char), LParen, RParen, Ident(String), Comma }

/// „20% od 150“ na svim jezicima WaveWM-a (radi bez obzira na izabrani jezik)
fn is_of(w: &str) -> bool {
    matches!(w.to_lowercase().as_str(), "od" | "of" | "von" | "de" | "du" | "z" | "iz" | "от" | "из" | "від" | "з" | "од")
}

fn tokenize(s: &str) -> Result<Vec<Tok>, String> {
    let mut out = Vec::new();
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() { i += 1; continue; }
        if c.is_ascii_digit() || ((c == '.' || c == ',') && chars.get(i + 1).is_some_and(|d| d.is_ascii_digit())) {
            let start = i;
            let mut seen_sep = false;
            while i < chars.len() {
                let d = chars[i];
                if d.is_ascii_digit() { i += 1; continue; }
                // zarez/tačka kao decimalni separator (samo jedan, i samo ako slijedi cifra)
                if (d == '.' || d == ',') && !seen_sep && chars.get(i + 1).is_some_and(|n| n.is_ascii_digit()) {
                    seen_sep = true; i += 1; continue;
                }
                break;
            }
            // naučni zapis 1e3
            if i < chars.len() && (chars[i] == 'e' || chars[i] == 'E')
                && chars.get(i + 1).is_some_and(|n| n.is_ascii_digit() || *n == '-' || *n == '+')
                && chars.get(i + 1).is_some_and(|n| *n != '-' && *n != '+' || chars.get(i + 2).is_some_and(|m| m.is_ascii_digit()))
            {
                i += 2;
                while i < chars.len() && chars[i].is_ascii_digit() { i += 1; }
            }
            let txt: String = chars[start..i].iter().collect::<String>().replace(',', ".");
            out.push(Tok::Num(txt.parse().map_err(|_| tr!("invalid number “%1”", txt))?));
            continue;
        }
        match c {
            '+' | '-' | '*' | '/' | '^' | '%' => out.push(Tok::Op(c)),
            '×' | '·' => out.push(Tok::Op('*')),
            '÷' | ':' => out.push(Tok::Op('/')),
            '(' => out.push(Tok::LParen),
            ')' => out.push(Tok::RParen),
            ';' => out.push(Tok::Comma),
            _ if c.is_alphabetic() || c == '_' => {
                let start = i;
                while i < chars.len() && (chars[i].is_alphanumeric() || chars[i] == '_') { i += 1; }
                let id: String = chars[start..i].iter().collect::<String>().to_lowercase();
                // "x" između brojeva = puta
                if id == "x" { out.push(Tok::Op('*')); } else { out.push(Tok::Ident(id)); }
                continue;
            }
            _ => return Err(tr!("unknown character “%1”", c)),
        }
        i += 1;
    }
    Ok(out)
}

struct Parser { t: Vec<Tok>, p: usize }

impl Parser {
    fn peek(&self) -> Option<&Tok> { self.t.get(self.p) }
    fn next(&mut self) -> Option<Tok> { let t = self.t.get(self.p).cloned(); self.p += 1; t }

    // izraz := term (('+'|'-') term)*
    fn expr(&mut self) -> Result<f64, String> {
        let mut v = self.term()?;
        while let Some(Tok::Op(c @ ('+' | '-'))) = self.peek().cloned() {
            self.next();
            let r = self.term()?;
            v = if c == '+' { v + r } else { v - r };
        }
        Ok(v)
    }
    // term := unarni (('*'|'/'|'%'|implicitno) unarni)*
    fn term(&mut self) -> Result<f64, String> {
        let mut v = self.unary()?;
        loop {
            match self.peek().cloned() {
                Some(Tok::Op(c @ ('*' | '/'))) => {
                    self.next();
                    let r = self.unary()?;
                    if c == '/' && r == 0.0 { return Err(tr!("division by zero")); }
                    v = if c == '*' { v * r } else { v / r };
                }
                // "20% od 150" / "20%" = 0.2
                Some(Tok::Op('%')) => {
                    self.next();
                    if let Some(Tok::Ident(w)) = self.peek().cloned() {
                        if is_of(&w) {
                            self.next();
                            let r = self.unary()?;
                            v = v / 100.0 * r;
                            continue;
                        }
                    }
                    v /= 100.0;
                }
                // 2(3+4), 2pi
                Some(Tok::LParen) | Some(Tok::Ident(_)) => {
                    if let Some(Tok::Ident(w)) = self.peek() { if is_of(w) { break; } }
                    let r = self.unary()?;
                    v *= r;
                }
                _ => break,
            }
        }
        Ok(v)
    }
    fn unary(&mut self) -> Result<f64, String> {
        match self.peek() {
            Some(Tok::Op('-')) => { self.next(); Ok(-self.unary()?) }
            Some(Tok::Op('+')) => { self.next(); self.unary() }
            _ => self.power(),
        }
    }
    // stepen je desno asocijativan: 2^3^2 = 2^9
    fn power(&mut self) -> Result<f64, String> {
        let base = self.atom()?;
        if let Some(Tok::Op('^')) = self.peek() {
            self.next();
            let e = self.unary()?;
            return Ok(base.powf(e));
        }
        Ok(base)
    }
    fn atom(&mut self) -> Result<f64, String> {
        match self.next() {
            Some(Tok::Num(n)) => Ok(n),
            Some(Tok::LParen) => {
                let v = self.expr()?;
                match self.next() { Some(Tok::RParen) => Ok(v), _ => Err(tr!("missing “)”")) }
            }
            Some(Tok::Ident(id)) => {
                match id.as_str() {
                    "pi" => return Ok(std::f64::consts::PI),
                    "e" => return Ok(std::f64::consts::E),
                    _ => {}
                }
                let f: fn(f64) -> f64 = match id.as_str() {
                    "sqrt" | "koren" => f64::sqrt,
                    "abs" => f64::abs,
                    "sin" => |x: f64| x.to_radians().sin(),
                    "cos" => |x: f64| x.to_radians().cos(),
                    "tan" | "tg" => |x: f64| x.to_radians().tan(),
                    "ln" => f64::ln,
                    "log" => f64::log10,
                    "round" => f64::round,
                    "floor" => f64::floor,
                    "ceil" => f64::ceil,
                    _ => return Err(tr!("unknown function “%1”", id)),
                };
                let arg = match self.peek() {
                    Some(Tok::LParen) => self.atom()?,
                    _ => self.unary()?,
                };
                Ok(f(arg))
            }
            Some(Tok::Comma) => Err(tr!("unexpected “;”")),
            Some(Tok::RParen) => Err(tr!("extra “)”")),
            Some(Tok::Op(c)) => Err(tr!("unexpected “%1”", c)),
            None => Err(tr!("incomplete expression")),
        }
    }
}

/// Izračunaj izraz.
pub fn eval(s: &str) -> Result<f64, String> {
    let t = tokenize(s)?;
    if t.is_empty() { return Err(tr!("empty expression")); }
    let mut p = Parser { t, p: 0 };
    let v = p.expr()?;
    if p.p < p.t.len() { return Err(tr!("unexpected text at the end")); }
    if !v.is_finite() { return Err(tr!("the result is not a number")); }
    Ok(v)
}

/// Liči li upit na račun (da se rezultat ponudi i bez `=`): ima cifru i operator, a ne liči na ime.
pub fn looks_like_math(s: &str) -> bool {
    let s = s.trim();
    s.chars().any(|c| c.is_ascii_digit())
        && s.chars().any(|c| "+-*/^%×÷()".contains(c))
        && s.chars().all(|c| c.is_ascii_digit() || c.is_whitespace() || "+-*/^%×÷().,".contains(c) || c.is_alphabetic())
        && eval(s).is_ok()
}

/// Rezultat za prikaz i kopiranje: cio broj bez decimala, inače do 10 značajnih decimala.
pub fn format(v: f64) -> String {
    if v == v.trunc() && v.abs() < 1e15 {
        return format!("{}", v as i64);
    }
    let s = format!("{:.10}", v);
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".into() } else { s.to_string() }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ev(s: &str) -> String { format(eval(s).unwrap()) }

    #[test]
    fn arithmetic_and_precedence() {
        assert_eq!(ev("15*1.2"), "18");
        assert_eq!(ev("15*1,2"), "18");
        assert_eq!(ev("2+3*4"), "14");
        assert_eq!(ev("(2+3)*4"), "20");
        assert_eq!(ev("2^3^2"), "512");
        assert_eq!(ev("-2^2"), "-4");
        assert_eq!(ev("10/4"), "2.5");
        assert_eq!(ev("1/3"), "0.3333333333");
        assert_eq!(ev("2(3+4)"), "14");
        assert_eq!(ev("3 x 4"), "12");
        assert_eq!(ev("12 ÷ 4 × 2"), "6");
        assert_eq!(ev("1e3 + 1"), "1001");
    }

    #[test]
    fn functions_constants_and_percent() {
        assert_eq!(ev("sqrt(16)"), "4");
        assert_eq!(ev("koren 9"), "3");
        assert_eq!(ev("round(2.6)"), "3");
        assert_eq!(ev("sin(90)"), "1");
        assert!(ev("2pi").starts_with("6.283185307"));
        assert_eq!(ev("20% od 150"), "30");
        for q in ["20% of 150", "20% von 150", "20% de 150", "20% z 150", "20% от 150", "20% від 150"] {
            assert_eq!(ev(q), "30", "{q}");
        }
        assert_eq!(ev("50%"), "0.5");
        assert_eq!(ev("200 + 10%*200"), "220");
    }

    #[test]
    fn errors_are_reported_not_panicked() {
        assert!(eval("1/0").is_err());
        assert!(eval("(2+3").is_err());
        assert!(eval("2+").is_err());
        assert!(eval("foo(2)").is_err());
        assert!(eval("").is_err());
        assert!(eval("2 3)").is_err());
        assert!(eval("sqrt(-1)").is_err());
    }

    #[test]
    fn math_detection() {
        assert!(looks_like_math("2+2"));
        assert!(looks_like_math("(3*4)"));
        assert!(!looks_like_math("firefox"));
        assert!(!looks_like_math("2"));
        assert!(!looks_like_math("gimp-2.10"));
    }
}
