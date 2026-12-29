struct Parser<'a> {
    text: &'a [u8],
    at: usize,
    depth: u8,
}

impl Parser<'_> {
    fn peek(&mut self) -> u8 {
        while self.text.get(self.at) == Some(&b' ') {
            self.at += 1;
        }
        self.text.get(self.at).copied().unwrap_or(0)
    }
    fn take(&mut self, c: u8) -> bool {
        let hit = self.peek() == c;
        self.at += hit as usize;
        hit
    }
    fn sum(&mut self) -> Option<f64> {
        let mut v = self.product()?;
        loop {
            if self.take(b'+') {
                v += self.product()?;
            } else if self.take(b'-') {
                v -= self.product()?;
            } else {
                return Some(v);
            }
        }
    }
    fn product(&mut self) -> Option<f64> {
        let mut v = self.power()?;
        loop {
            if self.take(b'*') || self.take(b'x') {
                v *= self.power()?;
            } else if self.take(b'/') {
                v /= self.power()?;
            } else {
                return Some(v);
            }
        }
    }
    fn power(&mut self) -> Option<f64> {
        let v = self.atom()?;
        if !self.take(b'^') {
            return Some(v);
        }
        self.depth += 1;
        if self.depth > 40 {
            return None;
        }
        let up = self.power()?;
        self.depth -= 1;
        Some(v.powf(up))
    }
    fn atom(&mut self) -> Option<f64> {
        self.depth += 1;
        if self.depth > 40 {
            return None;
        }
        let v = if self.take(b'-') {
            -self.power()?
        } else if self.take(b'(') {
            let v = self.sum()?;
            if !self.take(b')') {
                return None;
            }
            v
        } else {
            self.peek();
            let start = self.at;
            while self.text.get(self.at).is_some_and(|c| c.is_ascii_digit() || *c == b'.') {
                self.at += 1;
            }
            std::str::from_utf8(&self.text[start..self.at]).ok()?.parse().ok()?
        };
        self.depth -= 1;
        Some(if self.take(b'%') { v / 100.0 } else { v })
    }
}

pub fn plain(text: &str) -> String {
    let b = text.as_bytes();
    let digits = |from: &[u8]| from.iter().take_while(|c| c.is_ascii_digit()).count();
    let mut out = String::with_capacity(text.len());
    for (i, c) in text.char_indices() {
        if c != ',' {
            out.push(c);
            continue;
        }
        let before = b[..i].iter().rev().take_while(|c| c.is_ascii_digit()).count();
        let thousands = (1..=3).contains(&before) && b[i - before] != b'0' && digits(&b[i + 1..]) == 3;
        if !thousands && !(before == 3 && digits(&b[i + 1..]) == 3) {
            out.push('.');
        }
    }
    out
}

pub fn eval(text: &str) -> Option<String> {
    let plain = plain(text.trim().trim_start_matches('='));
    let operator = plain.trim_start_matches('-').contains(['+', '-', '*', '/', '^', '%', 'x']);
    if !operator || !plain.bytes().any(|b| b.is_ascii_digit()) {
        return None;
    }
    let mut p = Parser { text: plain.as_bytes(), at: 0, depth: 0 };
    let v = p.sum()?;
    if p.peek() != 0 || !v.is_finite() {
        return None;
    }
    if v.abs() >= 1e15 || (v != 0.0 && v.abs() < 1e-6) {
        return Some(format!("{v:e}"));
    }
    let s = format!("{v:.8}");
    Some(s.trim_end_matches('0').trim_end_matches('.').to_string())
}

#[cfg(test)]
mod tests {
    use super::eval;

    #[test]
    fn arithmetic() {
        assert_eq!(eval("2+3*4").as_deref(), Some("14"));
        assert_eq!(eval("(1+2)^2/3").as_deref(), Some("3"));
        assert_eq!(eval("200*15%").as_deref(), Some("30"));
        assert_eq!(eval("0,1+0,2").as_deref(), Some("0.3"));
    }

    #[test]
    fn leaves_words_alone() {
        assert_eq!(eval("firefox"), None);
        assert_eq!(eval("7"), None);
        assert_eq!(eval("1/0"), None);
        assert_eq!(eval("3+"), None);
    }
}
