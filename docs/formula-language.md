# Formula language

Estimate cells, assembly quantities, and later custom-field formulas share this language.

## Grammar

```
formula     := expr
expr        := or
or          := and ("or" and)*
and         := not ("and" not)*
not         := "not" not | comparison
comparison  := sum (("=" | "!=" | "<" | "<=" | ">" | ">=") sum)*
sum         := product (("+" | "-") product)*
product     := power (("*" | "/") power)*
power       := unary ("^" power)?
unary       := ("+" | "-") unary | primary
primary     := number [unit] | string | "true" | "false" | ident | ident "(" args ")" | "[" name "]" | "(" expr ")"
```

A leading `=` is ignored so spreadsheet users can type `=[qty] * [unit_cost]`.

## Types

- number (decimal)
- quantity with unit (`ft`, `in`, `m`, `sqft`, `sqm`, `lf`, `ea`, `hr`, `sq`)
- money
- boolean
- text
- date (`YYYY-MM-DD`)

`length × length = area`. Adding incompatible units is an error.

## Functions

`ceil`, `floor`, `round(x, n)`, `min`, `max`, `abs`, `if(cond, a, b)`, `lookup(table, key)`, `tier(qty, table)`, `convert(qty, unit)`.

## Variables

The caller supplies a context of estimate parameters, takeoff measurements, custom fields, and row cells such as `[qty]` and `[unit_cost]`. An unknown variable becomes a cell error value. Evaluation never panics.

## Sandbox

- Maximum expression length: 4096
- Maximum AST depth: 32
- Maximum evaluation steps: 10,000
- No I/O
- `lookup` is a bounded table read, not a loop

## Cell references and order

Named formulas form a dependency graph. Evaluation uses a topological sort. A cycle is reported as `a -> b -> a`.
