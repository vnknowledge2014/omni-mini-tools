//! Vietnamese Gross <-> Net Salary (2026 5-bracket 15.5M/6.2M default + 2020-2025 toggle)
//! and EVN 6-tier electricity tariff (10/05/2025) + VAT + appliance watt-hour calculator.

use super::{num, round2};
use crate::common::*;
use omni_utility_core::{Result, ToolOutput};
use serde_json::{json, Value};

#[derive(Clone, Copy)]
struct PitRegime {
    name: &'static str,
    personal: f64,
    dependent: f64,
    social_health_insurance_cap: f64,
    unemployment_insurance_caps: [f64; 4],
    brackets: &'static [(f64, f64, &'static str)],
}

const REGIME_2026: PitRegime = PitRegime {
    name: "2026",
    personal: 15_500_000.0,
    dependent: 6_200_000.0,
    social_health_insurance_cap: 46_800_000.0,
    // 20 * 2026 regional min wages [5.31M, 4.73M, 4.14M, 3.70M]
    unemployment_insurance_caps: [106_200_000.0, 94_600_000.0, 82_800_000.0, 74_000_000.0],
    brackets: &[
        (10_000_000.0, 0.05, "Bracket 1 (up to 10M)"),
        (20_000_000.0, 0.10, "Bracket 2 (10M – 30M)"),
        (30_000_000.0, 0.20, "Bracket 3 (30M – 60M)"),
        (40_000_000.0, 0.30, "Bracket 4 (60M – 100M)"),
        (f64::INFINITY, 0.35, "Bracket 5 (over 100M)"),
    ],
};

const REGIME_2025: PitRegime = PitRegime {
    name: "2025",
    personal: 11_000_000.0,
    dependent: 4_400_000.0,
    social_health_insurance_cap: 46_800_000.0,
    unemployment_insurance_caps: [99_200_000.0, 88_200_000.0, 77_200_000.0, 69_000_000.0],
    brackets: &[
        (5_000_000.0, 0.05, "Bracket 1 (up to 5M)"),
        (5_000_000.0, 0.10, "Bracket 2 (5M – 10M)"),
        (8_000_000.0, 0.15, "Bracket 3 (10M – 18M)"),
        (14_000_000.0, 0.20, "Bracket 4 (18M – 32M)"),
        (20_000_000.0, 0.25, "Bracket 5 (32M – 52M)"),
        (28_000_000.0, 0.30, "Bracket 6 (52M – 80M)"),
        (f64::INFINITY, 0.35, "Bracket 7 (over 80M)"),
    ],
};

struct SalaryBreakdown {
    gross: f64,
    social_insurance: f64,
    health_insurance: f64,
    unemployment_insurance: f64,
    insurance: f64,
    taxable: f64,
    pit: f64,
    net: f64,
    bracket_rows: Vec<Value>,
    employer_social_insurance: f64,
    employer_health_insurance: f64,
    employer_unemployment_insurance: f64,
    employer_total_insurance: f64,
}

fn eval_salary(
    gross: f64,
    dependents: f64,
    ins_salary_override: Option<f64>,
    social_health_insurance_cap: f64,
    unemployment_insurance_cap: f64,
    regime: PitRegime,
) -> SalaryBreakdown {
    let ins_base = ins_salary_override.unwrap_or(gross).max(0.0);
    let social_insurance_base = ins_base.min(social_health_insurance_cap);
    let unemployment_insurance_base = ins_base.min(unemployment_insurance_cap);
    let social_insurance = social_insurance_base * 0.08;
    let health_insurance = social_insurance_base * 0.015;
    let unemployment_insurance = unemployment_insurance_base * 0.01;
    let insurance = social_insurance + health_insurance + unemployment_insurance;

    let taxable = (gross - insurance - regime.personal - dependents * regime.dependent).max(0.0);
    let mut pit = 0.0;
    let mut left = taxable;
    let mut bracket_rows = Vec::new();
    for &(limit, rate, label) in regime.brackets {
        let take = if left > 0.0 { left.min(limit) } else { 0.0 };
        let btax = take * rate;
        pit += btax;
        left -= take;
        bracket_rows.push(json!({
            "bracket": label,
            "rate_percent": rate * 100.0,
            "taxable": round2(take),
            "tax": round2(btax)
        }));
    }

    let employer_social_insurance = social_insurance_base * 0.175;
    let employer_health_insurance = social_insurance_base * 0.03;
    let employer_unemployment_insurance = unemployment_insurance_base * 0.01;
    let employer_total_insurance =
        employer_social_insurance + employer_health_insurance + employer_unemployment_insurance;

    SalaryBreakdown {
        gross,
        social_insurance,
        health_insurance,
        unemployment_insurance,
        insurance,
        taxable,
        pit,
        net: gross - insurance - pit,
        bracket_rows,
        employer_social_insurance,
        employer_health_insurance,
        employer_unemployment_insurance,
        employer_total_insurance,
    }
}

pub fn run_salary(input: &Value) -> Result<ToolOutput> {
    let regime_str = str_field(input, &["regime", "year", "law"])
        .unwrap_or("2026")
        .trim()
        .to_ascii_lowercase();
    let regime = if regime_str.contains("2025") || regime_str.contains("2020") {
        REGIME_2025
    } else {
        REGIME_2026
    };
    let dependents = num(input, &["dependents"], 0.0).max(0.0);
    let region = u64_or(input, "region", 1).clamp(1, 4) as usize;
    let default_unemployment_insurance_cap = regime.unemployment_insurance_caps[region - 1];
    let insurance_cap = num(
        input,
        &["insurance_cap"],
        regime.social_health_insurance_cap,
    )
    .max(0.0);
    let unemployment_insurance_cap = num(
        input,
        &["unemployment_insurance_cap"],
        if input.get("region").is_some() || input.get("insurance_cap").is_none() {
            default_unemployment_insurance_cap
        } else {
            insurance_cap
        },
    )
    .max(0.0);

    let ins_override = input
        .get("insurance_salary")
        .or_else(|| input.get("ins_salary"))
        .and_then(|v| {
            v.as_f64()
                .or_else(|| v.as_str().and_then(|s| s.replace(',', ".").parse().ok()))
        });

    let mode = str_field(input, &["mode", "direction"]).unwrap_or_else(|| {
        if input.get("net").is_some() && input.get("gross").is_none() {
            "net-to-gross"
        } else {
            "gross-to-net"
        }
    });

    let bd = if mode == "net-to-gross" {
        let target_net = num(input, &["net", "salary", "amount"], 0.0).max(0.0);
        let mut lo = target_net;
        let mut hi = (target_net * 2.0 + 100_000_000.0).max(1.0);
        while eval_salary(
            hi,
            dependents,
            ins_override,
            insurance_cap,
            unemployment_insurance_cap,
            regime,
        )
        .net < target_net
        {
            hi *= 2.0;
            if hi > 1e15 {
                break;
            }
        }
        for _ in 0..80 {
            let mid = 0.5 * (lo + hi);
            let sim = eval_salary(
                mid,
                dependents,
                ins_override,
                insurance_cap,
                unemployment_insurance_cap,
                regime,
            );
            if sim.net < target_net {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        let g = 0.5 * (lo + hi);
        eval_salary(
            g,
            dependents,
            ins_override,
            insurance_cap,
            unemployment_insurance_cap,
            regime,
        )
    } else {
        let g = num(input, &["gross", "salary", "amount"], 0.0).max(0.0);
        eval_salary(
            g,
            dependents,
            ins_override,
            insurance_cap,
            unemployment_insurance_cap,
            regime,
        )
    };

    Ok(ToolOutput::json(json!({
        "regime": regime.name,
        "mode": mode,
        "region": region,
        "gross": round2(bd.gross),
        "social_insurance": round2(bd.social_insurance),
        "health_insurance": round2(bd.health_insurance),
        "unemployment_insurance": round2(bd.unemployment_insurance),
        "insurance": round2(bd.insurance),
        "deductions": {
            "personal": regime.personal,
            "dependents": dependents * regime.dependent,
            "total": regime.personal + dependents * regime.dependent
        },
        "taxable": round2(bd.taxable),
        "pit": round2(bd.pit),
        "brackets": bd.bracket_rows,
        "net": round2(bd.net),
        "dependents": dependents,
        "employer": {
            "social_insurance": round2(bd.employer_social_insurance),
            "health_insurance": round2(bd.employer_health_insurance),
            "unemployment_insurance": round2(bd.employer_unemployment_insurance),
            "total_insurance": round2(bd.employer_total_insurance),
            "total_cost": round2(bd.gross + bd.employer_total_insurance)
        }
    })))
}

// EVN residential 6-tier tariff effective 10/05/2025 (VND/kWh, pre-VAT)
const EVN_TIERS_2025_05: [(f64, f64, &str); 6] = [
    (50.0, 1_984.0, "Tier 1 (0 – 50 kWh)"),
    (50.0, 2_050.0, "Tier 2 (51 – 100 kWh)"),
    (100.0, 2_380.0, "Tier 3 (101 – 200 kWh)"),
    (100.0, 2_998.0, "Tier 4 (201 – 300 kWh)"),
    (100.0, 3_350.0, "Tier 5 (301 – 400 kWh)"),
    (f64::INFINITY, 3_460.0, "Tier 6 (401 kWh and above)"),
];

pub fn run_electricity(input: &Value) -> Result<ToolOutput> {
    let mut devices_out = Vec::new();
    let devices_kwh = if let Some(devs) = input.get("devices").and_then(Value::as_array) {
        let mut sum_kwh = 0.0;
        for d in devs {
            let name = str_field(d, &["name"]).unwrap_or("Device");
            let watts = num(d, &["watts", "power", "w"], 0.0).max(0.0);
            let qty = num(d, &["qty", "quantity"], 1.0).max(0.0);
            let hours = num(d, &["hours_per_day", "hours"], 1.0).max(0.0);
            let days = num(d, &["days"], 30.0).max(0.0);
            let dkwh = watts * qty * hours * days / 1000.0;
            sum_kwh += dkwh;
            devices_out.push(json!({
                "name": name,
                "watts": watts,
                "qty": qty,
                "hours_per_day": hours,
                "days": days,
                "kwh": round2(dkwh)
            }));
        }
        Some(sum_kwh)
    } else {
        None
    };

    let kwh = devices_kwh
        .unwrap_or_else(|| num(input, &["kwh", "usage"], 0.0))
        .max(0.0);

    let explicit_tiers = input.get("tiers").and_then(Value::as_array);
    let explicit_flat_price = input.get("price").and_then(Value::as_f64);
    let mode = str_field(input, &["mode"]).unwrap_or("evn");

    let mut breakdown = Vec::new();
    let subtotal = if let Some(tiers) = explicit_tiers {
        let mut rem = kwh;
        let mut sum = 0.0;
        for (i, t) in tiers.iter().enumerate() {
            let limit = num(t, &["limit"], f64::INFINITY);
            let p = num(t, &["price"], 0.0);
            let take = rem.min(limit).max(0.0);
            let amt = take * p;
            sum += amt;
            rem -= take;
            breakdown.push(json!({
                "tier": i + 1,
                "kwh": round2(take),
                "unit_price": p,
                "amount": round2(amt)
            }));
            if rem <= 0.0 {
                break;
            }
        }
        sum
    } else if mode == "flat" || (explicit_flat_price.is_some() && input.get("mode").is_none()) {
        let p = explicit_flat_price.unwrap_or(3000.0);
        let amt = kwh * p;
        breakdown.push(json!({
            "tier": "Flat rate",
            "kwh": round2(kwh),
            "unit_price": p,
            "amount": round2(amt)
        }));
        amt
    } else {
        let mut rem = kwh;
        let mut sum = 0.0;
        for (i, &(limit, price, label)) in EVN_TIERS_2025_05.iter().enumerate() {
            let take = rem.min(limit).max(0.0);
            let amt = take * price;
            sum += amt;
            rem -= take;
            breakdown.push(json!({
                "tier": i + 1,
                "label": label,
                "kwh": round2(take),
                "unit_price": price,
                "amount": round2(amt)
            }));
        }
        sum
    };

    let vat_enabled = input.get("vat").and_then(Value::as_bool).unwrap_or(false)
        || input.get("vat_rate").is_some();
    let vat_rate = if vat_enabled {
        num(input, &["vat_rate"], 8.0).clamp(0.0, 20.0)
    } else {
        0.0
    };
    let vat_amount = subtotal * vat_rate / 100.0;
    let total = subtotal + vat_amount;

    Ok(ToolOutput::json(json!({
        "tariff": if explicit_tiers.is_some() {
            "custom"
        } else if mode == "flat" || (explicit_flat_price.is_some() && input.get("mode").is_none()) {
            "flat"
        } else {
            "EVN-2025-05-10"
        },
        "kwh": round2(kwh),
        "cost_before_vat": round2(subtotal),
        "vat_enabled": vat_enabled,
        "vat_rate": vat_rate,
        "vat_amount": round2(vat_amount),
        "cost": round2(total),
        "cost_with_vat_8": round2(subtotal * 1.08),
        "cost_with_vat_10": round2(subtotal * 1.10),
        "avg_price_per_kwh": if kwh > 0.0 { round2(total / kwh) } else { 0.0 },
        "breakdown": breakdown,
        "devices": devices_out
    })))
}
