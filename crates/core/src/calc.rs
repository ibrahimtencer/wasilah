#[derive(Clone, Copy, Debug, PartialEq)]
enum Token {
    Number(f64),
    Operator(char),
    Open,
    Close,
}

fn tokens(text: &str) -> Option<Vec<Token>> {
    let chars: Vec<char> = text.chars().filter(|c| !c.is_whitespace()).collect();
    let mut found = Vec::new();
    let mut at = 0;
    while at < chars.len() {
        let c = chars[at];
        if c.is_ascii_digit() || c == '.' || c == ',' {
            let end = (at..chars.len()).find(|&index| !(chars[index].is_ascii_digit() || chars[index] == '.' || chars[index] == ',')).unwrap_or(chars.len());
            found.push(Token::Number(chars[at..end].iter().map(|c| if *c == ',' { '.' } else { *c }).collect::<String>().parse().ok()?));
            at = end;
        } else {
            found.push(match c {
                '(' => Token::Open,
                ')' => Token::Close,
                '+' | '-' | '*' | '/' | '^' | '%' => Token::Operator(c),
                _ => None?,
            });
            at += 1;
        }
    }
    Some(found)
}

struct Parser {
    tokens: Vec<Token>,
    at: usize,
}

impl Parser {
    fn peek(&self) -> Option<Token> {
        self.tokens.get(self.at).copied()
    }

    fn next(&mut self) -> Option<Token> {
        let token = self.peek();
        self.at += 1;
        token
    }

    fn sum(&mut self) -> Option<f64> {
        let mut value = self.product()?;
        while let Some(Token::Operator(operator @ ('+' | '-'))) = self.peek() {
            self.at += 1;
            let right = self.product()?;
            value = if operator == '+' { value + right } else { value - right };
        }
        Some(value)
    }

    fn product(&mut self) -> Option<f64> {
        let mut value = self.power()?;
        while let Some(Token::Operator(operator @ ('*' | '/' | '%'))) = self.peek() {
            self.at += 1;
            let right = self.power()?;
            value = match operator {
                '*' => value * right,
                '/' if right != 0.0 => value / right,
                '%' if right != 0.0 => (value.trunc() % right.trunc()).trunc(),
                _ => None?,
            };
        }
        Some(value)
    }

    fn power(&mut self) -> Option<f64> {
        //^ groups from the right, as in 2^3^2 = 2^9
        let base = self.unary()?;
        if self.peek() == Some(Token::Operator('^')) {
            self.at += 1;
            Some(base.powf(self.power()?))
        } else {
            Some(base)
        }
    }

    fn unary(&mut self) -> Option<f64> {
        match self.next()? {
            Token::Operator('-') => Some(-self.unary()?),
            Token::Operator('+') => self.unary(),
            Token::Number(number) => Some(number),
            Token::Open => {
                let value = self.sum()?;
                (self.next()? == Token::Close).then_some(value)
            }
            _ => None,
        }
    }
}

pub fn evaluate(expression: &str) -> Option<f64> {
    //evaluates arithmetic with + - * / ^ % and parentheses, where % is the integer remainder as in bc
    let mut parser = Parser { tokens: tokens(expression)?, at: 0 };
    let value = parser.sum()?;
    (parser.at == parser.tokens.len() && value.is_finite()).then_some(value)
}

pub fn format(value: f64) -> String {
    //up to ten decimals, without trailing zeros
    let text = format!("{value:.10}");
    let trimmed = text.trim_end_matches('0').trim_end_matches('.');
    if trimmed == "-0" { "0".to_string() } else { trimmed.to_string() }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(expression: &str) -> Option<String> {
        evaluate(expression).map(format)
    }

    #[test]
    fn arithmetic() {
        assert_eq!(shown("2*(3+4)"), Some("14".into()));
        assert_eq!(shown("1 + 2 * 3 - 4 / 8"), Some("6.5".into()));
        assert_eq!(shown("2^3^2"), Some("512".into()));
        assert_eq!(shown("-2^2"), Some("4".into()));
        assert_eq!(shown("17 % 5"), Some("2".into()));
        assert_eq!(shown("1/3"), Some("0.3333333333".into()));
        assert_eq!(shown("2,5*2"), Some("5".into()));
        assert_eq!(shown("0.1+0.2"), Some("0.3".into()));
    }

    #[test]
    fn mistakes() {
        assert_eq!(shown("1/0"), None);
        assert_eq!(shown("(1+2"), None);
        assert_eq!(shown("1+"), None);
        assert_eq!(shown("2x"), None);
        assert_eq!(shown("1..2"), None);
    }
}
