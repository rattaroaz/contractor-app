use std::collections::{BTreeMap, BTreeSet};

use rust_decimal::Decimal;

use crate::parse::Ast;
use crate::units::{Dim, Unit, mul_units};
use crate::{FormulaError, MAX_STEPS, Value};

/// Lookup tables and named values supplied by the caller.
#[derive(Clone, Debug, Default)]
pub struct Context {
    /// Named values: estimate parameters, takeoff measurements, custom fields, row cells.
    pub vars: BTreeMap<String, Value>,
    /// Named lookup tables.
    pub tables: BTreeMap<String, BTreeMap<String, Value>>,
}

impl Context {
    /// Empty context.
    pub fn new() -> Self {
        Self::default()
    }

    /// Insert a variable.
    pub fn set(&mut self, name: impl Into<String>, value: Value) {
        self.vars.insert(name.into(), value);
    }
}

/// Sandbox limits.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// Max evaluation steps.
    pub max_steps: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self { max_steps: MAX_STEPS }
    }
}

/// Evaluate a parsed AST.
pub fn evaluate_parsed(ast: &Ast, ctx: &Context) -> Value {
    let mut steps = 0usize;
    match eval_ast(ast, ctx, &mut steps, Limits::default()) {
        Ok(value) => value,
        Err(err) => Value::Error(err),
    }
}

/// Parse is done by the caller; this evaluates source after parse errors are handled.
pub fn evaluate(ast: &Ast, ctx: &Context) -> Value {
    evaluate_parsed(ast, ctx)
}

fn eval_ast(ast: &Ast, ctx: &Context, steps: &mut usize, limits: Limits) -> Result<Value, FormulaError> {
    *steps += 1;
    if *steps > limits.max_steps {
        return Err(FormulaError::new("limit", "evaluation exceeded max steps"));
    }
    match ast {
        Ast::Number { text, unit } => {
            let amount = Decimal::from_str_exact(text)
                .map_err(|_| FormulaError::new("parse", format!("invalid number {text}")))?;
            Ok(match unit {
                Some(unit) => Value::Quantity { amount, unit: *unit },
                None => Value::Number(amount),
            })
        }
        Ast::Text(text) => Ok(Value::Text(text.clone())),
        Ast::Bool(v) => Ok(Value::Bool(*v)),
        Ast::Var(name) => ctx
            .vars
            .get(name)
            .cloned()
            .ok_or_else(|| FormulaError::new("unknown", format!("unknown variable {name}"))),
        Ast::Unary { op, expr } => {
            let value = eval_ast(expr, ctx, steps, limits)?;
            match op.as_str() {
                "+" => Ok(value),
                "-" => negate(value),
                "not" => Ok(Value::Bool(!as_bool(&value)?)),
                other => Err(FormulaError::new("eval", format!("unknown unary {other}"))),
            }
        }
        Ast::Binary { op, left, right } => {
            if op == "and" {
                let l = as_bool(&eval_ast(left, ctx, steps, limits)?)?;
                if !l {
                    return Ok(Value::Bool(false));
                }
                return Ok(Value::Bool(as_bool(&eval_ast(right, ctx, steps, limits)?)?));
            }
            if op == "or" {
                let l = as_bool(&eval_ast(left, ctx, steps, limits)?)?;
                if l {
                    return Ok(Value::Bool(true));
                }
                return Ok(Value::Bool(as_bool(&eval_ast(right, ctx, steps, limits)?)?));
            }
            let l = eval_ast(left, ctx, steps, limits)?;
            let r = eval_ast(right, ctx, steps, limits)?;
            binary(op, l, r)
        }
        Ast::Call { name, args } => call(name, args, ctx, steps, limits),
    }
}

fn call(name: &str, args: &[Ast], ctx: &Context, steps: &mut usize, limits: Limits) -> Result<Value, FormulaError> {
    match name {
        "if" => {
            if args.len() != 3 {
                return Err(FormulaError::new("eval", "if expects 3 arguments"));
            }
            if as_bool(&eval_ast(&args[0], ctx, steps, limits)?)? {
                eval_ast(&args[1], ctx, steps, limits)
            } else {
                eval_ast(&args[2], ctx, steps, limits)
            }
        }
        "lookup" => {
            if args.len() != 2 {
                return Err(FormulaError::new("eval", "lookup expects table and key"));
            }
            let table = match &args[0] {
                Ast::Var(name) | Ast::Text(name) => name.clone(),
                other => match eval_ast(other, ctx, steps, limits)? {
                    Value::Text(name) => name,
                    _ => return Err(FormulaError::new("eval", "lookup table must be a name")),
                },
            };
            let key = eval_ast(&args[1], ctx, steps, limits)?.display();
            let Some(map) = ctx.tables.get(&table) else {
                return Err(FormulaError::new("unknown", format!("unknown table {table}")));
            };
            if map.len() > 10_000 {
                return Err(FormulaError::new("limit", "lookup table exceeds bound"));
            }
            map.get(&key)
                .cloned()
                .ok_or_else(|| FormulaError::new("unknown", format!("lookup miss {key}")))
        }
        "convert" => {
            if args.len() != 2 {
                return Err(FormulaError::new("eval", "convert expects quantity and unit"));
            }
            let qty = eval_ast(&args[0], ctx, steps, limits)?;
            let unit_name = match &args[1] {
                Ast::Var(name) | Ast::Text(name) => name.clone(),
                other => eval_ast(other, ctx, steps, limits)?.display(),
            };
            let target = Unit::parse(&unit_name)
                .ok_or_else(|| FormulaError::new("unit", format!("unknown unit {unit_name}")))?;
            match qty {
                Value::Quantity { amount, unit } => Ok(Value::Quantity {
                    amount: unit.convert(amount, target)?,
                    unit: target,
                }),
                Value::Number(amount) => Ok(Value::Quantity { amount, unit: target }),
                _ => Err(FormulaError::new("type", "convert expects a quantity")),
            }
        }
        "ceil" | "floor" | "abs" => {
            if args.len() != 1 {
                return Err(FormulaError::new("eval", format!("{name} expects 1 argument")));
            }
            map_number(eval_ast(&args[0], ctx, steps, limits)?, |n| match name {
                "ceil" => n.ceil(),
                "floor" => n.floor(),
                _ => n.abs(),
            })
        }
        "round" => {
            if args.len() != 2 {
                return Err(FormulaError::new("eval", "round expects value and digits"));
            }
            let value = eval_ast(&args[0], ctx, steps, limits)?;
            let digits = as_number(&eval_ast(&args[1], ctx, steps, limits)?)?
                .to_string()
                .parse::<u32>()
                .map_err(|_| FormulaError::new("eval", "round digits must be an integer"))?;
            map_number(value, |n| n.round_dp(digits))
        }
        "tier" => {
            if args.len() != 2 {
                return Err(FormulaError::new("eval", "tier expects quantity and table"));
            }
            let qty = as_number(&eval_ast(&args[0], ctx, steps, limits)?)?;
            let table = match &args[1] {
                Ast::Var(name) | Ast::Text(name) => name.clone(),
                other => match eval_ast(other, ctx, steps, limits)? {
                    Value::Text(name) => name,
                    _ => return Err(FormulaError::new("eval", "tier table must be a name")),
                },
            };
            let Some(map) = ctx.tables.get(&table) else {
                return Err(FormulaError::new("unknown", format!("unknown table {table}")));
            };
            let mut best: Option<(rust_decimal::Decimal, Value)> = None;
            for (key, value) in map {
                let Ok(threshold) = key.parse::<rust_decimal::Decimal>() else {
                    continue;
                };
                if threshold <= qty && best.as_ref().is_none_or(|(prev, _)| threshold >= *prev) {
                    best = Some((threshold, value.clone()));
                }
            }
            best.map(|(_, value)| value)
                .ok_or_else(|| FormulaError::new("unknown", "tier miss"))
        }
        "min" | "max" => {
            if args.len() < 2 {
                return Err(FormulaError::new(
                    "eval",
                    format!("{name} expects at least 2 arguments"),
                ));
            }
            let mut best = as_number(&eval_ast(&args[0], ctx, steps, limits)?)?;
            for arg in &args[1..] {
                let n = as_number(&eval_ast(arg, ctx, steps, limits)?)?;
                best = if name == "min" { best.min(n) } else { best.max(n) };
            }
            Ok(Value::Number(best))
        }
        other => Err(FormulaError::new("eval", format!("unknown function {other}"))),
    }
}

fn binary(op: &str, left: Value, right: Value) -> Result<Value, FormulaError> {
    match op {
        "+" | "-" => add_sub(op, left, right),
        "*" => mul(left, right),
        "/" => div(left, right),
        "^" => {
            let base = as_number(&left)?;
            let exp = as_number(&right)?;
            let out = pow_decimal(base, exp)?;
            Ok(Value::Number(out))
        }
        "=" | "!=" | "<" | "<=" | ">" | ">=" => compare(op, left, right),
        other => Err(FormulaError::new("eval", format!("unknown operator {other}"))),
    }
}

fn add_sub(op: &str, left: Value, right: Value) -> Result<Value, FormulaError> {
    match (left, right) {
        (Value::Number(a), Value::Number(b)) => Ok(Value::Number(if op == "+" { a + b } else { a - b })),
        (Value::Quantity { amount: a, unit: ua }, Value::Quantity { amount: b, unit: ub }) => {
            if ua.dim() != ub.dim() {
                return Err(FormulaError::new(
                    "unit",
                    format!("cannot add {} and {}", ua.code(), ub.code()),
                ));
            }
            let b_conv = ub.convert(b, ua)?;
            Ok(Value::Quantity {
                amount: if op == "+" { a + b_conv } else { a - b_conv },
                unit: ua,
            })
        }
        (Value::Money { minor: a, currency: ca }, Value::Money { minor: b, currency: cb }) => {
            if ca != cb {
                return Err(FormulaError::new("unit", "currency mismatch"));
            }
            Ok(Value::Money {
                minor: if op == "+" { a + b } else { a - b },
                currency: ca,
            })
        }
        (Value::Date(a), Value::Date(b)) if op == "-" => Ok(Value::Text(format!("{a} minus {b}"))),
        (l, r) => Err(FormulaError::new(
            "type",
            format!("cannot {op} {} and {}", l.display(), r.display()),
        )),
    }
}

fn mul(left: Value, right: Value) -> Result<Value, FormulaError> {
    match (left, right) {
        (Value::Number(a), Value::Number(b)) => Ok(Value::Number(a * b)),
        (Value::Number(a), Value::Quantity { amount, unit }) | (Value::Quantity { amount, unit }, Value::Number(a)) => {
            Ok(Value::Quantity {
                amount: a * amount,
                unit,
            })
        }
        (Value::Quantity { amount: a, unit: ua }, Value::Quantity { amount: b, unit: ub }) => {
            let unit = mul_units(ua, ub)?;
            let a_base = if ua.dim() == Dim::Length {
                ua.convert(a, Unit::Ft)?
            } else {
                a
            };
            let b_base = if ub.dim() == Dim::Length {
                ub.convert(b, Unit::Ft)?
            } else {
                b
            };
            Ok(Value::Quantity {
                amount: a_base * b_base,
                unit,
            })
        }
        (Value::Money { minor, currency }, Value::Number(n)) | (Value::Number(n), Value::Money { minor, currency }) => {
            let product = Decimal::from(minor) * n;
            let rounded = product.round_dp(0);
            let minor = rounded
                .to_string()
                .parse::<i64>()
                .map_err(|_| FormulaError::new("overflow", "money overflow"))?;
            Ok(Value::Money { minor, currency })
        }
        (l, r) => Err(FormulaError::new(
            "type",
            format!("cannot multiply {} and {}", l.display(), r.display()),
        )),
    }
}

fn div(left: Value, right: Value) -> Result<Value, FormulaError> {
    let denom = as_number(&right).or_else(|_| match &right {
        Value::Quantity { amount, .. } => Ok(*amount),
        _ => Err(FormulaError::new("type", "divisor must be numeric")),
    })?;
    if denom.is_zero() {
        return Err(FormulaError::new("div0", "division by zero"));
    }
    match (left, right) {
        (Value::Number(a), Value::Number(_)) => Ok(Value::Number(a / denom)),
        (Value::Quantity { amount, unit }, Value::Number(_)) => Ok(Value::Quantity {
            amount: amount / denom,
            unit,
        }),
        (Value::Quantity { amount: a, unit: ua }, Value::Quantity { amount: b, unit: ub }) if ua.dim() == ub.dim() => {
            let b_conv = ub.convert(b, ua)?;
            if b_conv.is_zero() {
                return Err(FormulaError::new("div0", "division by zero"));
            }
            Ok(Value::Number(a / b_conv))
        }
        (Value::Money { minor, currency }, Value::Number(_)) => Ok(Value::Money {
            minor: (Decimal::from(minor) / denom)
                .round_dp(0)
                .to_string()
                .parse()
                .unwrap_or(0),
            currency,
        }),
        (l, r) => Err(FormulaError::new(
            "type",
            format!("cannot divide {} by {}", l.display(), r.display()),
        )),
    }
}

fn compare(op: &str, left: Value, right: Value) -> Result<Value, FormulaError> {
    let ord = match (&left, &right) {
        (Value::Number(a), Value::Number(b)) => a.cmp(b),
        (Value::Text(a), Value::Text(b)) | (Value::Date(a), Value::Date(b)) => a.cmp(b),
        (Value::Bool(a), Value::Bool(b)) => a.cmp(b),
        (Value::Quantity { amount: a, unit: ua }, Value::Quantity { amount: b, unit: ub }) => {
            let b_conv = ub.convert(*b, *ua)?;
            a.cmp(&b_conv)
        }
        _ => {
            return Err(FormulaError::new("type", "cannot compare these values"));
        }
    };
    let result = match op {
        "=" => ord.is_eq(),
        "!=" => !ord.is_eq(),
        "<" => ord.is_lt(),
        "<=" => !ord.is_gt(),
        ">" => ord.is_gt(),
        ">=" => !ord.is_lt(),
        _ => false,
    };
    Ok(Value::Bool(result))
}

fn pow_decimal(base: Decimal, exp: Decimal) -> Result<Decimal, FormulaError> {
    if exp.fract().is_zero() {
        let mut n = exp
            .to_string()
            .parse::<i32>()
            .map_err(|_| FormulaError::new("eval", "power exponent out of range"))?;
        let mut acc = Decimal::ONE;
        let mut b = if n < 0 {
            n = -n;
            if base.is_zero() {
                return Err(FormulaError::new("div0", "division by zero"));
            }
            Decimal::ONE / base
        } else {
            base
        };
        while n > 0 {
            if n % 2 == 1 {
                acc = acc
                    .checked_mul(b)
                    .ok_or_else(|| FormulaError::new("eval", "power overflow"))?;
            }
            n /= 2;
            if n > 0 {
                b = b
                    .checked_mul(b)
                    .ok_or_else(|| FormulaError::new("eval", "power overflow"))?;
            }
        }
        Ok(acc)
    } else {
        Err(FormulaError::new("eval", "non-integer exponents are not supported"))
    }
}

fn negate(value: Value) -> Result<Value, FormulaError> {
    match value {
        Value::Number(n) => Ok(Value::Number(-n)),
        Value::Quantity { amount, unit } => Ok(Value::Quantity { amount: -amount, unit }),
        Value::Money { minor, currency } => Ok(Value::Money {
            minor: -minor,
            currency,
        }),
        other => Err(FormulaError::new("type", format!("cannot negate {}", other.display()))),
    }
}

fn map_number(value: Value, f: impl Fn(Decimal) -> Decimal) -> Result<Value, FormulaError> {
    match value {
        Value::Number(n) => Ok(Value::Number(f(n))),
        Value::Quantity { amount, unit } => Ok(Value::Quantity {
            amount: f(amount),
            unit,
        }),
        other => Err(FormulaError::new(
            "type",
            format!("expected number, got {}", other.display()),
        )),
    }
}

fn as_number(value: &Value) -> Result<Decimal, FormulaError> {
    match value {
        Value::Number(n) => Ok(*n),
        Value::Quantity { amount, .. } => Ok(*amount),
        Value::Money { minor, .. } => Ok(Decimal::from(*minor) / Decimal::from(100)),
        other => Err(FormulaError::new(
            "type",
            format!("expected number, got {}", other.display()),
        )),
    }
}

fn as_bool(value: &Value) -> Result<bool, FormulaError> {
    match value {
        Value::Bool(v) => Ok(*v),
        Value::Number(n) => Ok(!n.is_zero()),
        other => Err(FormulaError::new(
            "type",
            format!("expected boolean, got {}", other.display()),
        )),
    }
}

/// Topological order of named formulas. Reports a cycle path.
pub fn topo_order(formulas: &[(String, String)]) -> Result<Vec<String>, FormulaError> {
    let mut deps: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let names: BTreeSet<String> = formulas.iter().map(|(n, _)| n.clone()).collect();
    for (name, source) in formulas {
        let vars = crate::parse(source)?.vars();
        let mut set = BTreeSet::new();
        for var in vars {
            if names.contains(&var) {
                set.insert(var);
            }
        }
        deps.insert(name.clone(), set);
    }
    let mut incoming: BTreeMap<String, usize> = names.iter().map(|n| (n.clone(), 0)).collect();
    for edges in deps.values() {
        for dep in edges {
            *incoming.get_mut(dep).unwrap() += 0;
        }
    }
    for (name, edges) in &deps {
        incoming.insert(name.clone(), edges.len());
    }
    let mut ready: Vec<String> = incoming
        .iter()
        .filter(|(_, n)| **n == 0)
        .map(|(k, _)| k.clone())
        .collect();
    ready.sort();
    let mut order = Vec::new();
    while let Some(name) = ready.first().cloned() {
        ready.remove(0);
        order.push(name.clone());
        for (other, edges) in &deps {
            if edges.contains(&name) {
                let count = incoming.get_mut(other).unwrap();
                *count -= 1;
                if *count == 0 {
                    ready.push(other.clone());
                    ready.sort();
                }
            }
        }
    }
    if order.len() != names.len() {
        let leftover: Vec<_> = names.into_iter().filter(|n| !order.contains(n)).collect();
        return Err(FormulaError::new("cycle", leftover.join(" -> ")));
    }
    Ok(order)
}
