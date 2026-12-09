//! Expression fields of the label template language (docs/annotation.md,
//! "Arithmetic and joining"): `{=prop.invert - prop.depth:.3f}`.
//!
//! A field whose name starts with '=' is an EXPRESSION over the same values a
//! plain field reads - a leader's or a label's - with numbers, `+ - * /`,
//! brackets, the comparisons `= <> < > <= >=`, the functions `FUNCTIONS`
//! names (`abs sqrt min max`, `if first`, `before after replace fixed upper
//! lower`), quoted text in single quotes and `&`, which joins its sides as
//! text. Its result goes through the field's steps as a value of its own
//! would, so `{=prop.width * prop.height:.2f}` is a number to two decimals and
//! `{=prop.material & ' ' & prop.size:upper}` is upper case.
//!
//! What a result IS follows from what went in, so a length stays a length and
//! keeps its steps (`{=length - 2:mm}`): the rules are `combine`'s. A value
//! the target lacks makes the whole field absent, and its line is dropped, as
//! a plain field's is - absent is not zero - unless `first` falls back past
//! it, or it is in the branch of an `if` that was not taken.
//!
//! A name in an expression is a value name as a plain field writes it, blanks
//! and all (`surface.Existing Ground`), made of letters, digits, '_' and '.';
//! a property named with any other character is read by a plain field only.

use std::ops::Range;

use crate::label_text::{LabelQuantity, LabelValue, format_fixed, format_value};

/// How deep brackets and signs may nest: far past any note a person writes,
/// and short of what would exhaust the stack of the thread that paints.
const MAX_DEPTH: usize = 64;
/// How many tokens one expression may hold: a long `a + b + c ...` is worked
/// out by recursion as deep as it is long.
const MAX_TOKENS: usize = 256;

/// Why an expression has no value: a value it names is not there (the line
/// is dropped), or what it was given cannot be worked with (the field prints
/// '?', and a template check refuses it).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    Absent(String),
    Invalid(String),
}

/// The most decimals `fixed` writes: a double's 15 to 17 significant digits
/// leave nine honest decimals on a value up to a million, far past what a
/// drawing prints.
const MAX_FIXED_DECIMALS: f64 = 9.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Comparison {
    Equal,
    NotEqual,
    Less,
    Greater,
    LessOrEqual,
    GreaterOrEqual,
}

impl Comparison {
    fn written(self) -> &'static str {
        match self {
            Comparison::Equal => "=",
            Comparison::NotEqual => "<>",
            Comparison::Less => "<",
            Comparison::Greater => ">",
            Comparison::LessOrEqual => "<=",
            Comparison::GreaterOrEqual => ">=",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Operator {
    Add,
    Subtract,
    Multiply,
    Divide,
    Join,
    Compare(Comparison),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Function {
    Abs,
    Sqrt,
    Min,
    Max,
    If,
    First,
    Before,
    After,
    Replace,
    Fixed,
    Upper,
    Lower,
}

/// Each function by the name it is written with, and the fewest and the most
/// values it takes.
const FUNCTIONS: [(&str, Function, usize, usize); 12] = [
    ("abs", Function::Abs, 1, 1),
    ("sqrt", Function::Sqrt, 1, 1),
    ("min", Function::Min, 2, usize::MAX),
    ("max", Function::Max, 2, usize::MAX),
    ("if", Function::If, 3, 3),
    ("first", Function::First, 2, usize::MAX),
    ("before", Function::Before, 2, 2),
    ("after", Function::After, 2, 2),
    ("replace", Function::Replace, 3, 3),
    ("fixed", Function::Fixed, 2, 2),
    ("upper", Function::Upper, 1, 1),
    ("lower", Function::Lower, 1, 1),
];

/// "abs, sqrt, ... and lower": what a refusal of an unknown function offers.
fn function_names() -> String {
    let names: Vec<&str> = FUNCTIONS.iter().map(|&(name, ..)| name).collect();
    match names.split_last() {
        Some((last, rest)) => format!("{} and {last}", rest.join(", ")),
        None => String::new(),
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Node {
    Number(f64),
    Text(String),
    Name(String),
    Negate(Box<Node>),
    Binary(Operator, Box<Node>, Box<Node>),
    Call(Function, Vec<Node>),
}

/// A parsed expression, and where in its text each value name was written -
/// what a rename rewrites.
#[derive(Clone, Debug, PartialEq)]
pub struct Expression {
    root: Node,
    names: Vec<(String, Range<usize>)>,
}

#[derive(Clone, Debug, PartialEq)]
enum Token {
    Number(f64),
    Text(String),
    Name(String),
    Symbol(char),
    Compare(Comparison),
}

fn is_name_start(character: char) -> bool {
    character.is_alphabetic() || character == '_'
}

fn is_name_part(character: char) -> bool {
    character.is_alphanumeric() || character == '_' || character == '.'
}

/// The text cut into tokens, each with the bytes it was written in.
fn tokenize(text: &str) -> Result<Vec<(Token, Range<usize>)>, String> {
    let characters: Vec<(usize, char)> = text.char_indices().collect();
    let end_of = |index: usize| characters.get(index).map_or(text.len(), |&(at, _)| at);
    let mut tokens = Vec::new();
    let mut i = 0;
    while i < characters.len() {
        let (start, character) = characters[i];
        if character.is_whitespace() {
            i += 1;
            continue;
        }
        let digit_at = |index: usize| {
            characters
                .get(index)
                .is_some_and(|&(_, next)| next.is_ascii_digit())
        };
        if character.is_ascii_digit() || (character == '.' && digit_at(i + 1)) {
            let mut j = i;
            while digit_at(j) {
                j += 1;
            }
            if characters.get(j).is_some_and(|&(_, next)| next == '.') {
                j += 1;
                while digit_at(j) {
                    j += 1;
                }
            }
            if characters
                .get(j)
                .is_some_and(|&(_, next)| next == 'e' || next == 'E')
            {
                let mut k = j + 1;
                if characters
                    .get(k)
                    .is_some_and(|&(_, next)| next == '+' || next == '-')
                {
                    k += 1;
                }
                if digit_at(k) {
                    while digit_at(k) {
                        k += 1;
                    }
                    j = k;
                }
            }
            let written = &text[start..end_of(j)];
            let number: f64 = written
                .parse()
                .map_err(|_| format!("'{written}' is not a number"))?;
            tokens.push((Token::Number(number), start..end_of(j)));
            i = j;
            continue;
        }
        if is_name_start(character) {
            // A name runs on across blanks while a name's character follows
            // them: "surface.Existing Ground - z" is one name and then "- z".
            let mut j = i;
            let mut last = i;
            while j < characters.len() {
                if is_name_part(characters[j].1) {
                    last = j;
                    j += 1;
                    continue;
                }
                let mut k = j;
                while k < characters.len() && characters[k].1 == ' ' {
                    k += 1;
                }
                if k > j && k < characters.len() && is_name_part(characters[k].1) {
                    j = k;
                    continue;
                }
                break;
            }
            let range = start..end_of(last + 1);
            tokens.push((Token::Name(text[range.clone()].to_owned()), range));
            i = last + 1;
            continue;
        }
        if character == '\'' {
            let Some(close) = characters[i + 1..]
                .iter()
                .position(|&(_, next)| next == '\'')
                .map(|at| at + i + 1)
            else {
                return Err(String::from("a quote ' is not closed"));
            };
            let range = start..end_of(close + 1);
            tokens.push((
                Token::Text(text[start + 1..characters[close].0].to_owned()),
                range,
            ));
            i = close + 1;
            continue;
        }
        let next = characters.get(i + 1).map(|&(_, next)| next);
        let comparison = match (character, next) {
            ('=', Some('=')) => return Err(String::from("'==' is written '=' in an expression")),
            ('!', Some('=')) => return Err(String::from("'!=' is written '<>' in an expression")),
            ('=', _) => Some((Comparison::Equal, 1)),
            ('<', Some('=')) => Some((Comparison::LessOrEqual, 2)),
            ('<', Some('>')) => Some((Comparison::NotEqual, 2)),
            ('<', _) => Some((Comparison::Less, 1)),
            ('>', Some('=')) => Some((Comparison::GreaterOrEqual, 2)),
            ('>', _) => Some((Comparison::Greater, 1)),
            _ => None,
        };
        if let Some((comparison, width)) = comparison {
            tokens.push((Token::Compare(comparison), start..end_of(i + width)));
            i += width;
            continue;
        }
        if "+-*/&(),".contains(character) {
            tokens.push((Token::Symbol(character), start..end_of(i + 1)));
            i += 1;
            continue;
        }
        return Err(format!("'{character}' has no meaning in an expression"));
    }
    Ok(tokens)
}

struct Parser {
    tokens: Vec<(Token, Range<usize>)>,
    at: usize,
    depth: usize,
    names: Vec<(String, Range<usize>)>,
}

impl Parser {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.at).map(|(token, _)| token)
    }

    fn take_symbol(&mut self, symbol: char) -> bool {
        if self.peek() == Some(&Token::Symbol(symbol)) {
            self.at += 1;
            return true;
        }
        false
    }

    fn deeper(&mut self) -> Result<(), String> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err(String::from("the expression nests too deeply"));
        }
        Ok(())
    }

    fn join(&mut self) -> Result<Node, String> {
        let mut node = self.comparison()?;
        while self.take_symbol('&') {
            let right = self.comparison()?;
            node = Node::Binary(Operator::Join, Box::new(node), Box::new(right));
        }
        Ok(node)
    }

    fn take_comparison(&mut self) -> Option<Comparison> {
        if let Some(&Token::Compare(comparison)) = self.peek() {
            self.at += 1;
            return Some(comparison);
        }
        None
    }

    /// One comparison at most: `0 < x < 5` would compare a truth value with
    /// 5 and always be true, so it is refused rather than read.
    fn comparison(&mut self) -> Result<Node, String> {
        let node = self.sum()?;
        let Some(comparison) = self.take_comparison() else {
            return Ok(node);
        };
        let right = self.sum()?;
        if let Some(&Token::Compare(next)) = self.peek() {
            return Err(format!(
                "comparisons do not chain ('{}' after '{}'): compare one pair at a time",
                next.written(),
                comparison.written()
            ));
        }
        Ok(Node::Binary(
            Operator::Compare(comparison),
            Box::new(node),
            Box::new(right),
        ))
    }

    fn sum(&mut self) -> Result<Node, String> {
        let mut node = self.product()?;
        loop {
            let operator = if self.take_symbol('+') {
                Operator::Add
            } else if self.take_symbol('-') {
                Operator::Subtract
            } else {
                return Ok(node);
            };
            let right = self.product()?;
            node = Node::Binary(operator, Box::new(node), Box::new(right));
        }
    }

    fn product(&mut self) -> Result<Node, String> {
        let mut node = self.unary()?;
        loop {
            let operator = if self.take_symbol('*') {
                Operator::Multiply
            } else if self.take_symbol('/') {
                Operator::Divide
            } else {
                return Ok(node);
            };
            let right = self.unary()?;
            node = Node::Binary(operator, Box::new(node), Box::new(right));
        }
    }

    fn unary(&mut self) -> Result<Node, String> {
        if self.take_symbol('-') {
            self.deeper()?;
            let inner = self.unary()?;
            self.depth -= 1;
            return Ok(Node::Negate(Box::new(inner)));
        }
        if self.take_symbol('+') {
            self.deeper()?;
            let inner = self.unary()?;
            self.depth -= 1;
            return Ok(inner);
        }
        self.primary()
    }

    fn primary(&mut self) -> Result<Node, String> {
        let Some((token, range)) = self.tokens.get(self.at).cloned() else {
            return Err(String::from("a value is missing at the end"));
        };
        self.at += 1;
        match token {
            Token::Number(number) => Ok(Node::Number(number)),
            Token::Text(text) => Ok(Node::Text(text)),
            Token::Symbol('(') => {
                self.deeper()?;
                let inner = self.join()?;
                self.depth -= 1;
                if !self.take_symbol(')') {
                    return Err(String::from("a bracket ( is not closed"));
                }
                Ok(inner)
            }
            Token::Name(name) => {
                if self.take_symbol('(') {
                    return self.call(&name);
                }
                self.names.push((name.clone(), range));
                Ok(Node::Name(name))
            }
            Token::Symbol(symbol) => Err(format!("a value is missing before '{symbol}'")),
            Token::Compare(comparison) => Err(format!(
                "a value is missing before '{}'",
                comparison.written()
            )),
        }
    }

    fn call(&mut self, name: &str) -> Result<Node, String> {
        let Some(&(_, function, fewest, most)) =
            FUNCTIONS.iter().find(|&&(written, ..)| written == name)
        else {
            return Err(format!("no function '{name}' ({} are)", function_names()));
        };
        self.deeper()?;
        let mut arguments = vec![self.join()?];
        while self.take_symbol(',') {
            arguments.push(self.join()?);
        }
        self.depth -= 1;
        if !self.take_symbol(')') {
            return Err(format!("{name}( is not closed"));
        }
        if arguments.len() < fewest || arguments.len() > most {
            let count = match fewest {
                1 => "one value",
                2 => "two values",
                _ => "three values",
            };
            return Err(if most == usize::MAX {
                format!("{name} takes {count} or more")
            } else {
                format!("{name} takes {count}")
            });
        }
        Ok(Node::Call(function, arguments))
    }
}

/// Parses the text after a field's '='. The reason, in words, when it is not
/// an expression.
pub fn parse_expression(text: &str) -> Result<Expression, String> {
    let tokens = tokenize(text)?;
    if tokens.is_empty() {
        return Err(String::from("an empty expression {=}"));
    }
    if tokens.len() > MAX_TOKENS {
        return Err(format!(
            "the expression is longer than {MAX_TOKENS} names, numbers and operators"
        ));
    }
    let mut parser = Parser {
        tokens,
        at: 0,
        depth: 0,
        names: Vec::new(),
    };
    let root = parser.join()?;
    if let Some((token, _)) = parser.tokens.get(parser.at) {
        return Err(match token {
            Token::Symbol(')') => String::from("a bracket ) has no ( before it"),
            Token::Symbol(symbol) => format!("'{symbol}' is not where an operator can be"),
            Token::Compare(comparison) => format!(
                "'{}' is not where an operator can be",
                comparison.written()
            ),
            Token::Number(_) | Token::Text(_) | Token::Name(_) => {
                String::from("two values with no operator between them")
            }
        });
    }
    Ok(Expression {
        root,
        names: parser.names,
    })
}

/// Whether `name` can be written in an expression as it is: what a rename
/// must keep to stay readable.
pub fn is_expression_name(name: &str) -> bool {
    matches!(tokenize(name).as_deref(), Ok([(Token::Name(written), _)]) if written == name)
}

/// A value in the middle of working one out: what it is, and whether it was
/// written as a number in the expression (which takes on the quantity of
/// what it meets: `length - 2` is still a length). `either` marks a value
/// standing in for a property while a template is checked: it is held as a
/// number, but may be text when the template is drawn.
struct Operand {
    value: LabelValue,
    literal: bool,
    what: String,
    either: bool,
}

impl Operand {
    fn worked(value: LabelValue, what: &str) -> Operand {
        Operand {
            value,
            literal: false,
            what: what.to_owned(),
            either: false,
        }
    }
}

fn is_angular(quantity: LabelQuantity) -> bool {
    matches!(quantity, LabelQuantity::Angle | LabelQuantity::Bearing)
}

/// The number of an operand; a text value is read as a number when it is
/// one (a property imported as text, "1.5"), and refused otherwise.
fn number_of(operand: &Operand) -> Result<(f64, LabelQuantity), Failure> {
    if operand.value.quantity != LabelQuantity::Text {
        return Ok((operand.value.number, operand.value.quantity));
    }
    match operand.value.text.trim().parse::<f64>() {
        Ok(number) if number.is_finite() => Ok((number, LabelQuantity::Number)),
        _ => Err(Failure::Invalid(format!(
            "{} is text, not a number",
            operand.what
        ))),
    }
}

fn is_whole(number: f64) -> bool {
    number.fract() == 0.0
}

/// What `a ± b` (and min, max) is. An angle meets an angle only: an angle is
/// held in radians, and a plain number added to one would be read as
/// radians where a person means degrees.
fn additive_quantity(
    operator: Operator,
    (a, a_literal, a_number): (LabelQuantity, bool, f64),
    (b, b_literal, b_number): (LabelQuantity, bool, f64),
    b_what: &str,
    a_what: &str,
) -> Result<LabelQuantity, Failure> {
    if is_angular(a) || is_angular(b) {
        if !(is_angular(a) && is_angular(b)) {
            let other = if is_angular(a) { b_what } else { a_what };
            return Err(Failure::Invalid(format!(
                "an angle meets an angle only, and {other} is not one"
            )));
        }
        let bearings = (a == LabelQuantity::Bearing, b == LabelQuantity::Bearing);
        return Ok(match (operator, bearings) {
            // The angle between two bearings.
            (Operator::Subtract, (true, true)) => LabelQuantity::Angle,
            (_, (true, _)) | (Operator::Add, (_, true)) => LabelQuantity::Bearing,
            _ => LabelQuantity::Angle,
        });
    }
    let literal_kept = |quantity: LabelQuantity, number: f64| {
        if quantity == LabelQuantity::Integer && !is_whole(number) {
            LabelQuantity::Number
        } else {
            quantity
        }
    };
    Ok(match (a_literal, b_literal) {
        (true, true) => LabelQuantity::Number,
        (true, false) => literal_kept(b, a_number),
        (false, true) => literal_kept(a, b_number),
        (false, false) if a == b => a,
        (false, false)
            if matches!(
                (a, b),
                (LabelQuantity::Chainage, LabelQuantity::Length)
                    | (LabelQuantity::Length, LabelQuantity::Chainage)
            ) =>
        {
            LabelQuantity::Chainage
        }
        _ => LabelQuantity::Number,
    })
}

/// An operand as text: text as it is, a number written in its own format -
/// what `&` joins and what the text functions read.
fn text_of(operand: &Operand) -> String {
    if operand.value.quantity == LabelQuantity::Text {
        operand.value.text.clone()
    } else {
        format_value(&operand.value)
    }
}

fn join_operands(a: &Operand, b: &Operand) -> Operand {
    Operand::worked(
        LabelValue::of_text(text_of(a) + &text_of(b)),
        "the joined text",
    )
}

/// A comparison's truth value: 1 for true, 0 for false, a whole number.
/// Text meets text by `=` and `<>` only, exactly as written; everything else
/// is compared as numbers, text that holds one read as one, with an angle
/// meeting an angle only as in a sum.
fn compare(comparison: Comparison, a: &Operand, b: &Operand) -> Result<Operand, Failure> {
    let is_text = |operand: &Operand| operand.value.quantity == LabelQuantity::Text;
    let equality = matches!(comparison, Comparison::Equal | Comparison::NotEqual);
    let truth = if equality && is_text(a) && is_text(b) {
        (a.value.text == b.value.text) == (comparison == Comparison::Equal)
    } else if equality && ((a.either && is_text(b)) || (b.either && is_text(a))) {
        // Checking: the property stands in as a number, and may be text when
        // drawn; either way the comparison has an answer.
        false
    } else {
        let number = |operand: &Operand, other: &Operand| {
            number_of(operand).map_err(|_| {
                Failure::Invalid(if equality {
                    format!(
                        "{} compares text with text or numbers with numbers, and {} is text \
                         beside {}",
                        comparison.written(),
                        operand.what,
                        other.what
                    )
                } else {
                    format!(
                        "{} compares numbers only, and {} is text",
                        comparison.written(),
                        operand.what
                    )
                })
            })
        };
        let (x, x_quantity) = number(a, b)?;
        let (y, y_quantity) = number(b, a)?;
        additive_quantity(
            Operator::Subtract,
            (x_quantity, a.literal, x),
            (y_quantity, b.literal, y),
            &b.what,
            &a.what,
        )?;
        if !(x.is_finite() && y.is_finite()) {
            return Err(Failure::Invalid(format!(
                "a value {} compares has no number",
                comparison.written()
            )));
        }
        match comparison {
            Comparison::Equal => x == y,
            Comparison::NotEqual => x != y,
            Comparison::Less => x < y,
            Comparison::Greater => x > y,
            Comparison::LessOrEqual => x <= y,
            Comparison::GreaterOrEqual => x >= y,
        }
    };
    Ok(Operand::worked(
        LabelValue::of(LabelQuantity::Integer, if truth { 1.0 } else { 0.0 }),
        "a comparison",
    ))
}

/// The text before the first `separator`; all of it when the separator is
/// not there (an empty one is never there).
fn before(text: &str, separator: &str) -> String {
    match text.find(separator).filter(|_| !separator.is_empty()) {
        Some(at) => text[..at].to_owned(),
        None => text.to_owned(),
    }
}

/// The text after the first `separator`; nothing when the separator is not
/// there, so that `before` and `after` together are always the whole text
/// less one separator.
fn after(text: &str, separator: &str) -> String {
    match text.find(separator).filter(|_| !separator.is_empty()) {
        Some(at) => text[at + separator.len()..].to_owned(),
        None => String::new(),
    }
}

/// `number` written with `places` decimals, as the `.Nf` step writes it.
fn fixed(number: &Operand, places: &Operand) -> Result<Operand, Failure> {
    let (value, quantity) = number_of(number)?;
    if is_angular(quantity) {
        return Err(Failure::Invalid(format!(
            "fixed takes no angle, and {} is one (an angle is held in radians)",
            number.what
        )));
    }
    if !value.is_finite() {
        return Err(Failure::Invalid(format!("{} has no number", number.what)));
    }
    let (places, _) = number_of(places)?;
    if !(is_whole(places) && (0.0..=MAX_FIXED_DECIMALS).contains(&places)) {
        return Err(Failure::Invalid(String::from(
            "fixed writes a whole number of decimals from 0 to 9",
        )));
    }
    Ok(Operand::worked(
        LabelValue::of_text(format_fixed(value, places as i32)),
        "a number written as text",
    ))
}

/// What a function other than `if` and `first` - which choose what they
/// work out - makes of its values, all worked out. The parser has counted
/// them.
fn apply_function(function: Function, operands: Vec<Operand>) -> Result<Operand, Failure> {
    let wrong_count =
        || Failure::Invalid(String::from("a function with the wrong count of values"));
    match function {
        Function::Abs | Function::Sqrt => {
            let Some(first) = operands.into_iter().next() else {
                return Err(wrong_count());
            };
            let (number, quantity) = number_of(&first)?;
            let value = if function == Function::Abs {
                LabelValue::of(quantity, number.abs())
            } else {
                // The side of a square of that area is a length.
                let quantity = if quantity == LabelQuantity::Area {
                    LabelQuantity::Length
                } else {
                    LabelQuantity::Number
                };
                LabelValue::of(quantity, number.sqrt())
            };
            Ok(Operand {
                value,
                literal: first.literal,
                what: first.what,
                either: false,
            })
        }
        Function::Min | Function::Max => {
            let mut operands = operands.into_iter();
            let Some(mut kept) = operands.next() else {
                return Err(wrong_count());
            };
            for next in operands {
                let (x, x_quantity) = number_of(&kept)?;
                let (y, y_quantity) = number_of(&next)?;
                let quantity = additive_quantity(
                    Operator::Add,
                    (x_quantity, kept.literal, x),
                    (y_quantity, next.literal, y),
                    &next.what,
                    &kept.what,
                )?;
                let take_next = if function == Function::Min {
                    y < x
                } else {
                    y > x
                };
                let number = if take_next { y } else { x };
                kept = Operand {
                    value: LabelValue::of(quantity, number),
                    literal: kept.literal && next.literal,
                    what: String::from("a value worked out"),
                    either: false,
                };
            }
            Ok(kept)
        }
        Function::Before | Function::After => {
            let [text, separator] = operands.as_slice() else {
                return Err(wrong_count());
            };
            let (text, separator) = (text_of(text), text_of(separator));
            let part = if function == Function::Before {
                before(&text, &separator)
            } else {
                after(&text, &separator)
            };
            Ok(Operand::worked(LabelValue::of_text(part), "a part of a text"))
        }
        Function::Replace => {
            let [text, find, with] = operands.as_slice() else {
                return Err(wrong_count());
            };
            let (text, find) = (text_of(text), text_of(find));
            // An empty text is found nowhere: str::replace would put `with`
            // between every two characters.
            let replaced = if find.is_empty() {
                text
            } else {
                text.replace(&find, &text_of(with))
            };
            Ok(Operand::worked(
                LabelValue::of_text(replaced),
                "a text replaced",
            ))
        }
        Function::Fixed => {
            let [number, places] = operands.as_slice() else {
                return Err(wrong_count());
            };
            fixed(number, places)
        }
        Function::Upper | Function::Lower => {
            let [text] = operands.as_slice() else {
                return Err(wrong_count());
            };
            // ASCII only, as the :upper and :lower steps are: the function and
            // the step give the same text.
            let text = if function == Function::Upper {
                text_of(text).to_ascii_uppercase()
            } else {
                text_of(text).to_ascii_lowercase()
            };
            Ok(Operand::worked(LabelValue::of_text(text), "a text"))
        }
        Function::If | Function::First => Err(wrong_count()),
    }
}

/// How an expression is worked out: of the values `lookup` gives, and, when
/// a template is being checked (`checking`, which answers the names that
/// may be a number or text), down every branch of `if` and `first`, so that
/// a mistake in a branch not taken with the stand-in values is still found.
struct Evaluator<'a> {
    lookup: &'a dyn Fn(&str) -> Option<LabelValue>,
    checking: Option<&'a dyn Fn(&str) -> bool>,
}

impl Evaluator<'_> {
    fn evaluate(&self, node: &Node) -> Result<Operand, Failure> {
        match node {
            Node::Number(number) => Ok(Operand {
                value: LabelValue::of(LabelQuantity::Number, *number),
                literal: true,
                what: String::from("a number"),
                either: false,
            }),
            Node::Text(text) => Ok(Operand::worked(
                LabelValue::of_text(text.clone()),
                &format!("'{text}'"),
            )),
            Node::Name(name) => match (self.lookup)(name) {
                Some(value) => Ok(Operand {
                    value,
                    literal: false,
                    what: name.clone(),
                    either: self.checking.is_some_and(|either| either(name)),
                }),
                None => Err(Failure::Absent(name.clone())),
            },
            Node::Negate(inner) => {
                let operand = self.evaluate(inner)?;
                let (number, quantity) = number_of(&operand)?;
                Ok(Operand {
                    value: LabelValue::of(quantity, -number),
                    literal: operand.literal,
                    what: operand.what,
                    either: false,
                })
            }
            Node::Binary(operator, left, right) => {
                let a = self.evaluate(left)?;
                let b = self.evaluate(right)?;
                combine(*operator, a, b)
            }
            Node::Call(Function::If, arguments) => self.choose(arguments),
            Node::Call(Function::First, arguments) => self.first_present(arguments),
            Node::Call(function, arguments) => {
                let mut operands = Vec::with_capacity(arguments.len());
                for argument in arguments {
                    operands.push(self.evaluate(argument)?);
                }
                apply_function(*function, operands)
            }
        }
    }

    /// `if(condition, then, else)`: the branch the condition picks, the other
    /// not worked out - its absence or its want of a number does not matter.
    /// A condition absent makes the result absent; one that is text, or no
    /// number, has no answer.
    fn choose(&self, arguments: &[Node]) -> Result<Operand, Failure> {
        let [condition, then, otherwise] = arguments else {
            return Err(Failure::Invalid(String::from("if takes three values")));
        };
        let condition = self.evaluate(condition)?;
        let truth = match number_of(&condition) {
            Ok((number, _)) if number.is_finite() => number != 0.0,
            Ok(_) => {
                return Err(Failure::Invalid(String::from(
                    "the condition of if has no number",
                )));
            }
            Err(_) => {
                return Err(Failure::Invalid(format!(
                    "the condition of if is {}, text, not a comparison or a number",
                    condition.what
                )));
            }
        };
        if self.checking.is_some() {
            // The steps are checked against the first branch.
            let then = self.evaluate(then)?;
            self.evaluate(otherwise)?;
            return Ok(then);
        }
        self.evaluate(if truth { then } else { otherwise })
    }

    /// `first(a, b, ...)`: the first value that is there. A value that is
    /// there but has no number counts as there - it prints '?' rather than
    /// being passed over - so a fallback never hides a mistake. Absent only
    /// when every one is.
    fn first_present(&self, arguments: &[Node]) -> Result<Operand, Failure> {
        let mut absent = None;
        let mut found = None;
        for argument in arguments {
            match self.evaluate(argument) {
                Ok(operand) if self.checking.is_none() => return Ok(operand),
                Ok(operand) => {
                    // The steps are checked against the first value.
                    if found.is_none() {
                        found = Some(operand);
                    }
                }
                Err(Failure::Absent(name)) => {
                    if absent.is_none() {
                        absent = Some(name);
                    }
                }
                Err(invalid) => return Err(invalid),
            }
        }
        match found {
            Some(operand) => Ok(operand),
            None => Err(Failure::Absent(absent.unwrap_or_default())),
        }
    }
}

fn combine(operator: Operator, a: Operand, b: Operand) -> Result<Operand, Failure> {
    if operator == Operator::Join {
        return Ok(join_operands(&a, &b));
    }
    if let Operator::Compare(comparison) = operator {
        return compare(comparison, &a, &b);
    }
    let (x, x_quantity) = number_of(&a)?;
    let (y, y_quantity) = number_of(&b)?;
    let literal = a.literal && b.literal;
    let (number, quantity) = match operator {
        Operator::Add | Operator::Subtract => {
            let quantity = additive_quantity(
                operator,
                (x_quantity, a.literal, x),
                (y_quantity, b.literal, y),
                &b.what,
                &a.what,
            )?;
            let number = if operator == Operator::Add {
                x + y
            } else {
                x - y
            };
            (number, quantity)
        }
        Operator::Multiply => {
            let quantity = match (a.literal, b.literal) {
                (true, true) => LabelQuantity::Number,
                (true, false) | (false, true) => {
                    let (quantity, factor) = if a.literal {
                        (y_quantity, x)
                    } else {
                        (x_quantity, y)
                    };
                    if quantity == LabelQuantity::Integer && !is_whole(factor) {
                        LabelQuantity::Number
                    } else {
                        quantity
                    }
                }
                (false, false)
                    if x_quantity == LabelQuantity::Length
                        && y_quantity == LabelQuantity::Length =>
                {
                    LabelQuantity::Area
                }
                (false, false) => LabelQuantity::Number,
            };
            (x * y, quantity)
        }
        Operator::Divide => {
            let quantity = if b.literal && !a.literal {
                if x_quantity == LabelQuantity::Integer {
                    LabelQuantity::Number
                } else {
                    x_quantity
                }
            } else if x_quantity == LabelQuantity::Area && y_quantity == LabelQuantity::Length {
                LabelQuantity::Length
            } else {
                LabelQuantity::Number
            };
            (x / y, quantity)
        }
        Operator::Join => return Ok(join_operands(&a, &b)),
        Operator::Compare(comparison) => return compare(comparison, &a, &b),
    };
    Ok(Operand {
        value: LabelValue::of(quantity, number),
        literal,
        what: String::from("a value worked out"),
        either: false,
    })
}

impl Expression {
    /// The value names it reads, each once, in the order written.
    pub fn names(&self) -> Vec<&str> {
        let mut names: Vec<&str> = Vec::new();
        for (name, _) in &self.names {
            if !names.contains(&name.as_str()) {
                names.push(name);
            }
        }
        names
    }

    /// The value it works out of the values `lookup` gives. A number may come
    /// out not finite - a division by nothing - and is then the caller's to
    /// print as it prints a value it cannot format.
    pub fn evaluate(
        &self,
        lookup: &dyn Fn(&str) -> Option<LabelValue>,
    ) -> Result<LabelValue, Failure> {
        let evaluator = Evaluator {
            lookup,
            checking: None,
        };
        evaluator.evaluate(&self.root).map(|operand| operand.value)
    }

    /// The value it works out of stand-in values, as a template is checked:
    /// both branches of every `if` and every value of every `first` are worked
    /// out, so a mistake in any of them is found, and the result is the first
    /// branch's. A name `either` answers - a property - stands in as a number
    /// but may be text when drawn, so `=` and `<>` between it and text are
    /// taken.
    pub fn check(
        &self,
        lookup: &dyn Fn(&str) -> Option<LabelValue>,
        either: &dyn Fn(&str) -> bool,
    ) -> Result<LabelValue, Failure> {
        let evaluator = Evaluator {
            lookup,
            checking: Some(either),
        };
        evaluator.evaluate(&self.root).map(|operand| operand.value)
    }

    /// `text` - the expression's own text, from which it was parsed - with
    /// each value name `rename` answers replaced; the operators, blanks and
    /// numbers as they were written. A new name an expression could not read
    /// as one name is not written: the name is kept.
    pub fn rename(&self, text: &str, rename: &dyn Fn(&str) -> Option<String>) -> String {
        let mut result = String::with_capacity(text.len());
        let mut from = 0;
        for (name, range) in &self.names {
            result.push_str(&text[from..range.start]);
            match rename(name) {
                Some(renamed) if is_expression_name(&renamed) => result.push_str(&renamed),
                _ => result.push_str(&text[range.clone()]),
            }
            from = range.end;
        }
        result.push_str(&text[from..]);
        result
    }
}
