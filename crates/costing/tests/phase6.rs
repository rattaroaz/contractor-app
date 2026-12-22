//! Phase 6 unit tests for overtime, match, costing, WIP, AIA, and tax.

use ca_core_domain::TaxTreatment;
use ca_costing::{
    AiaLineInput, BillingTaxInput, CostColumns, EtcMethod, MarginAlertInput, MatchLine, MatchTolerances, OvertimeRules,
    PrevailingRate, RetainageStepDown, billing_tax, certificate_expired, compute_aia_application, compute_eac,
    compute_etc, five_column, margin_alert, percent_complete_draw, roll_forward_stored, select_prevailing_rate,
    split_overtime, three_way_match, wip_row,
};
use rust_decimal::Decimal;

fn d(n: i64) -> Decimal {
    Decimal::from(n)
}

#[test]
fn p6_t1_overtime_split_and_prevailing_wage() {
    let rules = OvertimeRules::default();
    let cases = [
        (vec![d(8), d(8), d(8), d(8), d(8)], d(40), d(0), d(0)),
        (vec![d(10), d(8), d(8), d(8), d(8)], d(40), d(2), d(0)),
        (vec![d(13), d(8), d(8), d(8), d(8)], d(40), d(4), d(1)),
        (vec![d(8), d(8), d(8), d(8), d(8), d(8)], d(40), d(8), d(0)),
    ];
    for (days, regular, ot, dt) in cases {
        let split = split_overtime(&days, &rules);
        assert_eq!(split.regular, regular);
        assert_eq!(split.overtime, ot);
        assert_eq!(split.double_time, dt);
    }
    let seventh = OvertimeRules {
        seventh_day_rule: true,
        weekly_ot_after_hours: None,
        daily_ot_after_hours: None,
        double_time_after_hours: None,
        ..OvertimeRules::default()
    };
    let split = split_overtime(&[d(8), d(8), d(8), d(8), d(8), d(8), d(10)], &seventh);
    assert_eq!(split.overtime, d(8));
    assert_eq!(split.double_time, d(2));

    let rates = vec![
        PrevailingRate {
            jurisdiction: "AZ".into(),
            trade_classification: "Painter".into(),
            base_rate_minor: 2500,
            fringe_rate_minor: 400,
            effective_from: "2026-01-01".into(),
            effective_to: Some("2026-06-30".into()),
        },
        PrevailingRate {
            jurisdiction: "AZ".into(),
            trade_classification: "Painter".into(),
            base_rate_minor: 2700,
            fringe_rate_minor: 450,
            effective_from: "2026-07-01".into(),
            effective_to: None,
        },
    ];
    let early = select_prevailing_rate(&rates, "AZ", "Painter", "2026-03-01").unwrap();
    assert_eq!(early.base_rate_minor, 2500);
    let late = select_prevailing_rate(&rates, "AZ", "Painter", "2026-12-20").unwrap();
    assert_eq!(late.base_rate_minor, 2700);
}

#[test]
fn p6_t2_three_way_match_tolerances_and_backorders() {
    let ok = three_way_match(
        &[MatchLine {
            ordered_qty: d(10),
            received_qty: d(10),
            billed_qty: d(10),
            po_unit_cost_minor: 1000,
            bill_unit_cost_minor: 1010,
        }],
        &MatchTolerances::default(),
    );
    assert_eq!(ok.status, "matched");
    let bad = three_way_match(
        &[MatchLine {
            ordered_qty: d(10),
            received_qty: d(6),
            billed_qty: d(10),
            po_unit_cost_minor: 1000,
            bill_unit_cost_minor: 1300,
        }],
        &MatchTolerances::default(),
    );
    assert_eq!(bad.status, "exception");
    assert_eq!(bad.backorder_qty, d(4));
    assert!(!bad.reasons.is_empty());
}

#[test]
fn p6_t5_etc_eac_override_and_alert_idempotent_inputs() {
    assert_eq!(
        compute_etc(10_000, 3_000, 2_000, 0, None, EtcMethod::RemainingBudget),
        5_000
    );
    assert_eq!(compute_eac(4_000, 0, 0, 5_000, None, EtcMethod::PercentComplete), 8_000);
    assert_eq!(
        compute_etc(10_000, 3_000, 2_000, 5_000, Some(1_250), EtcMethod::PercentComplete),
        1_250
    );
    let cols = five_column(
        &CostColumns {
            budget_minor: 10_000,
            approved_co_minor: 1_000,
            committed_minor: 2_000,
            actual_minor: 3_000,
            forecast_adjustment_minor: 0,
        },
        4_000,
        None,
        EtcMethod::RemainingBudget,
    );
    assert_eq!(cols.revised_budget_minor, 11_000);
    assert_eq!(cols.eac_minor, 11_000);
    let alert = MarginAlertInput {
        pct_spent_bp: 8600,
        pct_complete_bp: 6000,
        projected_margin_bp: 1500,
        spent_threshold_bp: 8500,
        complete_threshold_bp: 7000,
        target_margin_bp: 2000,
    };
    assert!(margin_alert(&alert));
    assert!(margin_alert(&alert));
}

#[test]
fn p6_t6_wip_worked_example() {
    // Contract $100,000, COs $10,000, EAC $80,000, cost to date $40,000 → 50% complete.
    // Earned $55,000. Billed $60,000 → overbilling $5,000. GP $15,000. Backlog $55,000.
    let row = wip_row(10_000_000, 1_000_000, 8_000_000, 4_000_000, 6_000_000, None);
    assert_eq!(row.revised_contract_minor, 11_000_000);
    assert_eq!(row.pct_complete_bp, 5_000);
    assert_eq!(row.earned_revenue_minor, 5_500_000);
    assert_eq!(row.overbilling_minor, 500_000);
    assert_eq!(row.underbilling_minor, 0);
    assert_eq!(row.gross_profit_to_date_minor, 1_500_000);
    assert_eq!(row.backlog_minor, 5_500_000);
    let under = wip_row(10_000_000, 0, 8_000_000, 4_000_000, 3_000_000, None);
    assert_eq!(under.underbilling_minor, 2_000_000);
}

#[test]
fn p6_t7_aia_three_periods_cos_stored_and_release() {
    let step = RetainageStepDown::default();
    let p1 = compute_aia_application(
        10_000_000,
        0,
        0,
        2_000,
        1000,
        Some(1000),
        Some(&step),
        &[AiaLineInput {
            scheduled_value_minor: 10_000_000,
            previous_completed_minor: 0,
            this_period_minor: 2_000_000,
            stored_materials_minor: 500_000,
            stored_installed_minor: 0,
        }],
    );
    assert_eq!(p1.lines[0].total_completed_stored_minor, 2_500_000);
    assert_eq!(p1.totals.retainage_minor, 250_000);
    assert_eq!(p1.totals.current_payment_due_minor, 2_250_000);

    let p2 = compute_aia_application(
        10_000_000,
        1_000_000,
        2_250_000,
        4_000,
        1000,
        Some(1000),
        Some(&step),
        &[AiaLineInput {
            scheduled_value_minor: 11_000_000,
            previous_completed_minor: 2_000_000,
            this_period_minor: 2_000_000,
            stored_materials_minor: 500_000,
            stored_installed_minor: 500_000,
        }],
    );
    assert_eq!(p2.lines[0].stored_materials_minor, 0);
    assert_eq!(p2.lines[0].this_period_minor, 2_500_000);
    assert_eq!(p2.lines[0].total_completed_stored_minor, 4_500_000);
    assert_eq!(p2.totals.net_change_by_cos_minor, 1_000_000);

    let p3 = compute_aia_application(
        10_000_000,
        1_000_000,
        p2.totals.total_earned_less_retainage_minor,
        6_000,
        1000,
        Some(500),
        Some(&step),
        &[AiaLineInput {
            scheduled_value_minor: 11_000_000,
            previous_completed_minor: 4_500_000,
            this_period_minor: 6_500_000,
            stored_materials_minor: 0,
            stored_installed_minor: 0,
        }],
    );
    assert_eq!(p3.totals.retainage_minor, 550_000);
    assert!(p3.totals.current_payment_due_minor > 0);
}

#[test]
fn p6_t17_tax_treatments_retainage_exemption_and_roll_forward() {
    let rate = Decimal::new(8, 2);
    let base = BillingTaxInput {
        gross_minor: 10_000,
        taxable_materials_minor: 4_000,
        tax_rate: rate,
        treatment: TaxTreatment::SeparatedMaterialsTaxed,
        tax_on_gross: true,
        retainage_minor: 1_000,
        exempt: false,
    };
    assert_eq!(billing_tax(&base), 320);
    let az = BillingTaxInput {
        treatment: TaxTreatment::AzPrimeContracting65pct,
        ..base.clone()
    };
    assert_eq!(billing_tax(&az), 520);
    let mrra = BillingTaxInput {
        treatment: TaxTreatment::AzMrra,
        ..base.clone()
    };
    assert_eq!(billing_tax(&mrra), 0);
    let net = BillingTaxInput {
        tax_on_gross: false,
        ..base.clone()
    };
    assert_eq!(billing_tax(&net), 240);
    let exempt = BillingTaxInput { exempt: true, ..base };
    assert_eq!(billing_tax(&exempt), 0);
    assert!(certificate_expired(Some("2026-01-01"), "2026-12-20"));
    assert!(!certificate_expired(Some("2027-01-01"), "2026-12-20"));
    assert_eq!(roll_forward_stored(800, 300), 500);
    let draw = percent_complete_draw(10_000, 5_000, 6_000, 500);
    assert_eq!(draw.draw_minor, 0);
    assert!(draw.warning.is_some());
}
