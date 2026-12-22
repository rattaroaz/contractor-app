# Costing rules (Phase 6)

## Hours rounding

Hours equal elapsed clock time minus unpaid breaks, then round to the nearest 0.25 hour, half away from zero.

## Overtime

Daily overtime starts after the company daily threshold. Double time starts after the daily double-time threshold. Weekly overtime converts remaining regular hours above the weekly threshold. The optional seventh-day rule treats the first 8 hours of a seventh consecutive worked day as overtime and the rest as double time.

## Burdened labor

`labor_cost_minor = hours × rate × (1 + burden_pct) + overtime and double-time premiums`. The snapshot is stored when a timesheet is approved. Prevailing-wage jobs use the rate in effect on the work date, including fringe.

## Committed cost policy

Issuing a purchase order or subcontractor work order posts committed cost. Approving a vendor bill (materials) or a subcontractor pay application (subs) posts actuals and reduces committed by the billed or approved amount. Receiving alone does not convert committed cost to actuals.

## ETC / EAC

Default ETC = `max(0, revised budget − actual − committed)`. Percent-complete method uses `EAC = actual / % complete` when percent complete is greater than zero. A PM override wins over both defaults. EAC = actual + committed + ETC. Projected variance = revised budget − EAC.

## WIP

Percent complete defaults to cost-to-cost (`cost to date / EAC`) unless a PM percent is stored. Earned revenue = revised contract × percent complete. Overbilling is billed minus earned when billed is higher; underbilling is the reverse. Backlog = revised contract − earned revenue.

## Ledger

Estimate approval posts budget. Approved change orders post `approved_co`. Corrections never edit posted ledger rows.
