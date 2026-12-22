use ca_formula::{Context, Unit, Value, detect_cycle, eval, evaluation_order, parse, pretty};
use rust_decimal::Decimal;

fn num(v: Value) -> Decimal {
    match v {
        Value::Number(n) => n,
        other => panic!("expected number, got {other:?}"),
    }
}

#[test]
fn p7_tier_picks_highest_matching_threshold() {
    let mut ctx = Context::new();
    let mut table = std::collections::BTreeMap::new();
    table.insert("1".into(), Value::Number(Decimal::from(10)));
    table.insert("10".into(), Value::Number(Decimal::from(8)));
    table.insert("50".into(), Value::Number(Decimal::from(6)));
    ctx.tables.insert("markup".into(), table);
    assert_eq!(num(eval("tier(12, markup)", &ctx)), Decimal::from(8));
}

#[test]
fn p3_t1_round_trip_and_units() {
    let ast = parse("[qty] * [unit_cost]").unwrap();
    let printed = pretty(&ast);
    let again = parse(&printed).unwrap();
    assert_eq!(pretty(&again), printed);

    let mut ctx = Context::new();
    ctx.set(
        "width",
        Value::Quantity {
            amount: Decimal::from(10),
            unit: Unit::Ft,
        },
    );
    ctx.set(
        "height",
        Value::Quantity {
            amount: Decimal::from(12),
            unit: Unit::Ft,
        },
    );
    match eval("width * height", &ctx) {
        Value::Quantity { amount, unit } => {
            assert_eq!(amount, Decimal::from(120));
            assert_eq!(unit, Unit::SqFt);
        }
        other => panic!("{other:?}"),
    }
    match eval("10 ft + 12 in", &Context::new()) {
        Value::Quantity { amount, unit } => {
            assert_eq!(unit, Unit::Ft);
            assert_eq!(amount, Decimal::from(11));
        }
        other => panic!("{other:?}"),
    }
    match eval("10 ft + 3 sqft", &Context::new()) {
        Value::Error(err) => assert_eq!(err.code, "unit"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn p3_t1_errors_not_panics() {
    assert!(matches!(eval("1 / 0", &Context::new()), Value::Error(err) if err.code == "div0"));
    assert!(matches!(eval("missing + 1", &Context::new()), Value::Error(err) if err.code == "unknown"));
    let cycle = detect_cycle(&[("a".into(), "[b] + 1".into()), ("b".into(), "[a] + 1".into())]).unwrap();
    assert!(cycle.len() >= 2, "{cycle:?}");
    let order = evaluation_order(&[("total".into(), "[sub] + 1".into()), ("sub".into(), "2".into())]).unwrap();
    assert_eq!(order, vec!["sub".to_string(), "total".to_string()]);
}

#[test]
fn p3_t1_functions_and_sandbox() {
    let ctx = Context::new();
    assert_eq!(num(eval("ceil(1.2)", &ctx)), Decimal::from(2));
    assert_eq!(num(eval("floor(1.8)", &ctx)), Decimal::from(1));
    assert_eq!(num(eval("round(1.235, 2)", &ctx)), Decimal::new(124, 2));
    assert_eq!(num(eval("min(3, 1, 2)", &ctx)), Decimal::from(1));
    assert_eq!(num(eval("max(3, 1, 2)", &ctx)), Decimal::from(3));
    assert_eq!(num(eval("abs(-4)", &ctx)), Decimal::from(4));
    assert_eq!(eval("if(true, 7, 9)", &ctx), Value::Number(Decimal::from(7)));
    match eval("convert(12 in, ft)", &ctx) {
        Value::Quantity { amount, unit } => {
            assert_eq!(unit, Unit::Ft);
            assert!((amount - Decimal::ONE).abs() < Decimal::new(1, 10));
        }
        other => panic!("{other:?}"),
    }
    let long = "1+".repeat(3000) + "1";
    assert!(matches!(eval(&long, &ctx), Value::Error(_)));
}

#[test]
fn p3_t1_fuzz_parser_never_panics() {
    let samples = [
        "",
        "=",
        "((((",
        "1 +",
        "[qty] *",
        "lookup(",
        "@@@",
        "1 2 3",
        "not not true",
        "\"unterminated",
        &"(".repeat(40),
        "convert(1 ft,)",
    ];
    for sample in samples {
        let _ = parse(sample);
        let _ = eval(sample, &Context::new());
    }
    let mut seed = 1u64;
    for _ in 0..400 {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        let len = (seed % 48) as usize;
        let text: String = (0..len)
            .map(|i| {
                let n = seed.wrapping_add(i as u64);
                char::from(b' ' + (n % 90) as u8)
            })
            .collect();
        let _ = parse(&text);
        let _ = eval(&text, &Context::new());
    }
}

#[test]
fn lookup_is_bounded_and_works() {
    let mut ctx = Context::new();
    ctx.tables.insert(
        "rates".into(),
        [("paint".into(), Value::Number(Decimal::from(12)))].into(),
    );
    assert_eq!(num(eval("lookup(rates, \"paint\")", &ctx)), Decimal::from(12));
}
