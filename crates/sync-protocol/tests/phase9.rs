//! Phase 9 merge properties and multi-device simulation.

use std::collections::BTreeMap;

use ca_sync_protocol::{Change, ChangeOp, FieldVersion, MergeOutcome, Replica, field_wins};
use proptest::prelude::*;
use serde_json::json;

fn hlc(ms: i64, device: &str) -> String {
    format!("{ms:013}-00000-{device}")
}

fn device(n: u8) -> String {
    format!("018f3c2a-7b1e-7c3d-8a4b-0123456789a{n}")
}

fn change(id: &str, table: &str, row: &str, field: &str, value: &str, ms: i64, dev: u8) -> Change {
    let mut fields = BTreeMap::new();
    fields.insert(field.into(), json!(value));
    Change::new(
        id,
        table,
        row,
        ChangeOp::Update,
        fields,
        hlc(ms, &device(dev)),
        device(dev),
        "co",
    )
}

#[test]
fn p9_t1_lww_is_commutative_associative_idempotent() {
    let a = change("c1", "accounts", "r1", "name", "A", 10, 1);
    let b = change("c2", "accounts", "r1", "phone", "1", 11, 2);
    let c = change("c3", "accounts", "r1", "name", "B", 12, 2);

    let mut left = Replica::new();
    left.apply(&a);
    left.apply(&b);
    left.apply(&c);

    let mut right = Replica::new();
    right.apply(&c);
    right.apply(&a);
    right.apply(&b);
    assert_eq!(left.checksum(), right.checksum());
    assert_eq!(left.row("accounts", "r1").unwrap()["name"], json!("B"));
    assert_eq!(left.row("accounts", "r1").unwrap()["phone"], json!("1"));

    let mut again = left.clone();
    again.apply(&a);
    again.apply(&b);
    again.apply(&c);
    assert_eq!(left.checksum(), again.checksum());
}

proptest! {
    #[test]
    fn p9_t1_random_field_writes_converge(seed in 0u64..200) {
        let mut writes = Vec::new();
        for i in 0..8 {
            let field = if i % 2 == 0 { "name" } else { "city" };
            writes.push(change(
                &format!("s{seed}-{i}"),
                "accounts",
                "r1",
                field,
                &format!("v{seed}-{i}"),
                10 + i as i64,
                (i % 3) as u8 + 1,
            ));
        }
        let mut forward = Replica::new();
        for change in &writes {
            forward.apply(change);
        }
        let mut reverse = Replica::new();
        for change in writes.iter().rev() {
            reverse.apply(change);
        }
        prop_assert_eq!(forward.checksum(), reverse.checksum());
    }
}

#[test]
fn p9_t2_simulation_thousands_of_seeds_converge() {
    let mut diverged = 0usize;
    for seed in 0..2000u64 {
        if !simulate_seed(seed) {
            diverged += 1;
        }
    }
    assert_eq!(diverged, 0, "simulation diverged");
}

fn simulate_seed(seed: u64) -> bool {
    let devices = 3 + (seed % 3) as usize;
    let mut server = Replica::new();
    let mut locals: Vec<Replica> = (0..devices).map(|_| Replica::new()).collect();
    let mut pending: Vec<Vec<Change>> = (0..devices).map(|_| Vec::new()).collect();
    let mut rng = seed.wrapping_mul(6364136223846793005).wrapping_add(1);

    for step in 0..24 {
        rng = rng.wrapping_mul(2862933555777941757).wrapping_add(3037000493);
        let dev = (rng as usize) % devices;
        let row = format!("r{}", rng % 4);
        let field = if rng & 1 == 0 { "name" } else { "notes" };
        let op = match rng % 11 {
            0 => ChangeOp::SoftDelete,
            1 => ChangeOp::Restore,
            _ => ChangeOp::Update,
        };
        let mut fields = BTreeMap::new();
        if op == ChangeOp::Update {
            fields.insert(field.into(), json!(format!("s{seed}-d{dev}-t{step}")));
        }
        if op == ChangeOp::SoftDelete {
            fields.insert(
                "deleted_at".into(),
                json!(hlc(1000 + step as i64, &device(dev as u8 + 1))),
            );
        }
        let change = Change::new(
            format!("{seed}-{dev}-{step}"),
            "accounts",
            row,
            op,
            fields,
            hlc(1000 + step as i64, &device(dev as u8 + 1)),
            device(dev as u8 + 1),
            "co",
        );
        locals[dev].apply(&change);
        pending[dev].push(change);
        if rng.is_multiple_of(5) {
            let target = (rng as usize / 7) % devices;
            flush(&mut locals[target], &mut pending[target], &mut server);
        }
        if rng.is_multiple_of(7) {
            // Duplicate delivery.
            if let Some(change) = pending[dev].last() {
                server.apply(change);
            }
        }
    }
    for dev in 0..devices {
        flush(&mut locals[dev], &mut pending[dev], &mut server);
    }
    for local in &mut locals {
        for change in server.log() {
            local.apply(change);
        }
    }
    let expected = server.checksum();
    locals.iter().all(|local| local.checksum() == expected)
}

fn flush(local: &mut Replica, pending: &mut Vec<Change>, server: &mut Replica) {
    for change in pending.drain(..) {
        server.apply(&change);
        local.apply(&change);
    }
}

#[test]
fn p9_t4_different_fields_survive_same_field_uses_hlc() {
    let mut replica = Replica::new();
    replica.apply(&change("a", "accounts", "r1", "name", "Local", 10, 1));
    replica.apply(&change("b", "accounts", "r1", "city", "Phoenix", 11, 2));
    replica.apply(&change("c", "accounts", "r1", "name", "Remote", 12, 2));
    let row = replica.row("accounts", "r1").unwrap();
    assert_eq!(row["name"], json!("Remote"));
    assert_eq!(row["city"], json!("Phoenix"));
}

#[test]
fn p9_t5_posted_invoice_creates_review_conflict() {
    let mut replica = Replica::new();
    let mut fields = BTreeMap::new();
    fields.insert("status".into(), json!("paid"));
    fields.insert("posted".into(), json!(1));
    fields.insert("total_minor".into(), json!(1000));
    replica.apply(&Change::new(
        "inv-1",
        "invoices",
        "i1",
        ChangeOp::Insert,
        fields,
        hlc(10, &device(1)),
        device(1),
        "co",
    ));
    let mut edit = BTreeMap::new();
    edit.insert("notes".into(), json!("changed"));
    let outcome = replica.apply(&Change::new(
        "inv-2",
        "invoices",
        "i1",
        ChangeOp::Update,
        edit,
        hlc(11, &device(2)),
        device(2),
        "co",
    ));
    assert!(matches!(outcome, MergeOutcome::Conflict { .. }));
}

#[test]
fn field_tie_breaks_on_device_id() {
    let left = FieldVersion {
        hlc: hlc(10, &device(1)),
        device_id: device(1),
    };
    let right = FieldVersion {
        hlc: hlc(10, &device(1)),
        device_id: device(2),
    };
    assert!(field_wins(&right, &left));
}
