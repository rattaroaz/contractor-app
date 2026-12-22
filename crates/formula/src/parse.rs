use crate::token::{Token, tokenize};
use crate::units::Unit;
use crate::{FormulaError, MAX_DEPTH};

/// Expression AST.
#[derive(Clone, Debug, PartialEq)]
pub enum Ast {
    /// Number, optionally with a unit.
    Number {
        /// Literal text.
        text: String,
        /// Unit if present.
        unit: Option<Unit>,
    },
    /// String.
    Text(String),
    /// Boolean.
    Bool(bool),
    /// Named variable.
    Var(String),
    /// Unary.
    Unary {
        /// `+` or `-` or `not`.
        op: String,
        /// Operand.
        expr: Box<Ast>,
    },
    /// Binary.
    Binary {
        /// Operator.
        op: String,
        /// Left.
        left: Box<Ast>,
        /// Right.
        right: Box<Ast>,
    },
    /// Function call.
    Call {
        /// Name.
        name: String,
        /// Arguments.
        args: Vec<Ast>,
    },
}

impl Ast {
    /// Variable names in this tree.
    pub fn vars(&self) -> Vec<String> {
        let mut out = Vec::new();
        self.collect_vars(&mut out);
        out.sort();
        out.dedup();
        out
    }

    fn collect_vars(&self, out: &mut Vec<String>) {
        match self {
            Self::Var(name) => out.push(name.clone()),
            Self::Unary { expr, .. } => expr.collect_vars(out),
            Self::Binary { left, right, .. } => {
                left.collect_vars(out);
                right.collect_vars(out);
            }
            Self::Call { args, .. } => {
                for arg in args {
                    arg.collect_vars(out);
                }
            }
            _ => {}
        }
    }

    /// Tree depth.
    pub fn depth(&self) -> usize {
        match self {
            Self::Unary { expr, .. } => 1 + expr.depth(),
            Self::Binary { left, right, .. } => 1 + left.depth().max(right.depth()),
            Self::Call { args, .. } => 1 + args.iter().map(Ast::depth).max().unwrap_or(0),
            _ => 1,
        }
    }
}

/// Parse a formula into an AST.
pub fn parse(source: &str) -> Result<Ast, FormulaError> {
    let tokens = tokenize(source)?;
    let mut parser = Parser { tokens, pos: 0 };
    let ast = parser.parse_or()?;
    if parser.peek() != &Token::Eof {
        return Err(FormulaError::new("parse", "unexpected trailing input"));
    }
    if ast.depth() > MAX_DEPTH {
        return Err(FormulaError::new("limit", "expression exceeds max AST depth"));
    }
    Ok(ast)
}

/// Pretty-print an AST so parse/print/parse round-trips.
pub fn pretty(ast: &Ast) -> String {
    match ast {
        Ast::Number { text, unit } => match unit {
            Some(unit) => format!("{text} {}", unit.code()),
            None => text.clone(),
        },
        Ast::Text(text) => format!("\"{text}\""),
        Ast::Bool(v) => {
            if *v {
                "true".into()
            } else {
                "false".into()
            }
        }
        Ast::Var(name) => format!("[{name}]"),
        Ast::Unary { op, expr } => format!("({op} {})", pretty(expr)),
        Ast::Binary { op, left, right } => format!("({} {op} {})", pretty(left), pretty(right)),
        Ast::Call { name, args } => {
            let inner = args.iter().map(pretty).collect::<Vec<_>>().join(", ");
            format!("{name}({inner})")
        }
    }
}

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
}

impl Parser {
    fn peek(&self) -> &Token {
        self.tokens.get(self.pos).unwrap_or(&Token::Eof)
    }

    fn bump(&mut self) -> Token {
        let tok = self.peek().clone();
        if self.pos < self.tokens.len() {
            self.pos += 1;
        }
        tok
    }

    fn parse_or(&mut self) -> Result<Ast, FormulaError> {
        let mut left = self.parse_and()?;
        while matches!(self.peek(), Token::Ident(name) if name.eq_ignore_ascii_case("or")) {
            self.bump();
            let right = self.parse_and()?;
            left = Ast::Binary {
                op: "or".into(),
                left: Box::new(left),
                right: Box::new(right),
            };
        }
        Ok(left)
    }

    fn parse_and(&mut self) -> Result<Ast, FormulaError> {
        let mut left = self.parse_not()?;
        while matches!(self.peek(), Token::Ident(name) if name.eq_ignore_ascii_case("and")) {
            self.bump();
            let right = self.parse_not()?;
            left = Ast::Binary {
                op: "and".into(),
                left: Box::new(left),
                right: Box::new(right),
            };
        }
        Ok(left)
    }

    fn parse_not(&mut self) -> Result<Ast, FormulaError> {
        if matches!(self.peek(), Token::Ident(name) if name.eq_ignore_ascii_case("not")) {
            self.bump();
            return Ok(Ast::Unary {
                op: "not".into(),
                expr: Box::new(self.parse_not()?),
            });
        }
        self.parse_cmp()
    }

    fn parse_cmp(&mut self) -> Result<Ast, FormulaError> {
        let mut left = self.parse_add()?;
        loop {
            let op = match self.peek() {
                Token::Eq => "=",
                Token::Ne => "!=",
                Token::Lt => "<",
                Token::Le => "<=",
                Token::Gt => ">",
                Token::Ge => ">=",
                _ => break,
            };
            self.bump();
            let right = self.parse_add()?;
            left = Ast::Binary {
                op: op.into(),
                left: Box::new(left),
                right: Box::new(right),
            };
        }
        Ok(left)
    }

    fn parse_add(&mut self) -> Result<Ast, FormulaError> {
        let mut left = self.parse_mul()?;
        loop {
            let op = match self.peek() {
                Token::Plus => "+",
                Token::Minus => "-",
                _ => break,
            };
            self.bump();
            let right = self.parse_mul()?;
            left = Ast::Binary {
                op: op.into(),
                left: Box::new(left),
                right: Box::new(right),
            };
        }
        Ok(left)
    }

    fn parse_mul(&mut self) -> Result<Ast, FormulaError> {
        let mut left = self.parse_pow()?;
        loop {
            let op = match self.peek() {
                Token::Star => "*",
                Token::Slash => "/",
                _ => break,
            };
            self.bump();
            let right = self.parse_pow()?;
            left = Ast::Binary {
                op: op.into(),
                left: Box::new(left),
                right: Box::new(right),
            };
        }
        Ok(left)
    }

    fn parse_pow(&mut self) -> Result<Ast, FormulaError> {
        let left = self.parse_unary()?;
        if matches!(self.peek(), Token::Caret) {
            self.bump();
            let right = self.parse_pow()?;
            return Ok(Ast::Binary {
                op: "^".into(),
                left: Box::new(left),
                right: Box::new(right),
            });
        }
        Ok(left)
    }

    fn parse_unary(&mut self) -> Result<Ast, FormulaError> {
        match self.peek() {
            Token::Plus => {
                self.bump();
                Ok(Ast::Unary {
                    op: "+".into(),
                    expr: Box::new(self.parse_unary()?),
                })
            }
            Token::Minus => {
                self.bump();
                Ok(Ast::Unary {
                    op: "-".into(),
                    expr: Box::new(self.parse_unary()?),
                })
            }
            _ => self.parse_primary(),
        }
    }

    fn parse_primary(&mut self) -> Result<Ast, FormulaError> {
        match self.bump() {
            Token::Number(text) => {
                let unit = if let Token::Ident(name) = self.peek() {
                    Unit::parse(name)
                } else {
                    None
                };
                if unit.is_some() {
                    self.bump();
                }
                Ok(Ast::Number { text, unit })
            }
            Token::Text(text) => Ok(Ast::Text(text)),
            Token::Ref(name) => Ok(Ast::Var(name)),
            Token::Ident(name) if name.eq_ignore_ascii_case("true") => Ok(Ast::Bool(true)),
            Token::Ident(name) if name.eq_ignore_ascii_case("false") => Ok(Ast::Bool(false)),
            Token::Ident(name) => {
                if matches!(self.peek(), Token::LParen) {
                    self.bump();
                    let mut args = Vec::new();
                    if !matches!(self.peek(), Token::RParen) {
                        loop {
                            args.push(self.parse_or()?);
                            if matches!(self.peek(), Token::Comma) {
                                self.bump();
                                continue;
                            }
                            break;
                        }
                    }
                    match self.bump() {
                        Token::RParen => Ok(Ast::Call {
                            name: name.to_ascii_lowercase(),
                            args,
                        }),
                        _ => Err(FormulaError::new("parse", "expected closing parenthesis")),
                    }
                } else {
                    Ok(Ast::Var(name))
                }
            }
            Token::LParen => {
                let inner = self.parse_or()?;
                match self.bump() {
                    Token::RParen => Ok(inner),
                    _ => Err(FormulaError::new("parse", "expected closing parenthesis")),
                }
            }
            other => Err(FormulaError::new("parse", format!("unexpected token {other:?}"))),
        }
    }
}
