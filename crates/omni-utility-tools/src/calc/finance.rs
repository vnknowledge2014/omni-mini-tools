//! Financial, loan, mortgage, investment, pricing, and bill-splitting calculators.

use super::words::vn_words_amount_str;
use super::{num, pct, round2, round4};
use crate::common::*;
use omni_utility_core::{Result, ToolError, ToolOutput};
use serde_json::{json, Value};

fn annuity(p: f64, annual_rate: f64, months: f64) -> f64 {
    let r = annual_rate / 12.0;
    if r == 0.0 {
        p / months
    } else {
        p * r * (1.0 + r).powf(months) / ((1.0 + r).powf(months) - 1.0)
    }
}

fn loan_schedule(
    p: f64,
    annual_rate_pct: f64,
    months: usize,
    method: &str,
) -> (f64, f64, f64, Vec<Value>) {
    let r_m = pct(annual_rate_pct) / 12.0;
    let m_f = months as f64;
    let mut rows = Vec::with_capacity(months);
    let mut bal = p;
    let mut total_interest = 0.0;
    let mut total_payment = 0.0;

    match method {
        "declining" | "reducing" | "giam-dan" => {
            let fixed_prin = p / m_f;
            for m in 1..=months {
                let interest = bal * r_m;
                let prin = if m == months { bal } else { fixed_prin };
                let pay = prin + interest;
                bal = (bal - prin).max(0.0);
                total_interest += interest;
                total_payment += pay;
                rows.push(json!({
                    "month": m,
                    "payment": round2(pay),
                    "principal": round2(prin),
                    "interest": round2(interest),
                    "balance": round2(bal)
                }));
            }
            let first = rows
                .first()
                .and_then(|r| r["payment"].as_f64())
                .unwrap_or(0.0);
            (first, total_payment, total_interest, rows)
        }
        "flat" | "lai-phang" => {
            let fixed_prin = p / m_f;
            let fixed_int = p * r_m;
            let pay = fixed_prin + fixed_int;
            for m in 1..=months {
                bal = (bal - fixed_prin).max(0.0);
                total_interest += fixed_int;
                total_payment += pay;
                rows.push(json!({
                    "month": m,
                    "payment": round2(pay),
                    "principal": round2(fixed_prin),
                    "interest": round2(fixed_int),
                    "balance": round2(bal)
                }));
            }
            (pay, total_payment, total_interest, rows)
        }
        _ => {
            let pay = annuity(p, pct(annual_rate_pct), m_f);
            for m in 1..=months {
                let interest = bal * r_m;
                let prin = if m == months {
                    bal
                } else {
                    (pay - interest).min(bal)
                };
                let actual_pay = if m == months { prin + interest } else { pay };
                bal = (bal - prin).max(0.0);
                total_interest += interest;
                total_payment += actual_pay;
                rows.push(json!({
                    "month": m,
                    "payment": round2(actual_pay),
                    "principal": round2(prin),
                    "interest": round2(interest),
                    "balance": round2(bal)
                }));
            }
            (pay, total_payment, total_interest, rows)
        }
    }
}

pub fn run(slug: &str, input: &Value) -> Result<ToolOutput> {
    let out = match slug {
        "loan-interest-calculator" | "emi-calculator" => {
            let p = num(input, &["principal", "amount", "loan", "p"], 0.0);
            let rate = num(input, &["rate", "annual_rate", "interest", "r"], 0.0);
            let years_opt = input.get("years").and_then(Value::as_f64);
            let months_f = if input.get("months").is_some()
                || input.get("term").is_some()
                || input.get("n").is_some()
            {
                num(input, &["months", "term", "n"], 0.0)
            } else if let Some(y) = years_opt {
                y * 12.0
            } else {
                0.0
            };
            if p <= 0.0 || months_f <= 0.0 {
                return Err(ToolError::field(
                    "principal",
                    "principal and term must be > 0",
                ));
            }
            let months = (months_f.round() as usize).clamp(1, 600);
            let method = str_field(input, &["method", "type"]).unwrap_or("annuity");
            let (monthly, total, total_int, schedule) = loan_schedule(p, rate, months, method);
            let first = schedule
                .first()
                .and_then(|r| r["payment"].as_f64())
                .unwrap_or(monthly);
            let last = schedule
                .last()
                .and_then(|r| r["payment"].as_f64())
                .unwrap_or(monthly);
            let (_, tot_ann, int_ann, _) = loan_schedule(p, rate, months, "annuity");
            let (_, tot_dec, int_dec, _) = loan_schedule(p, rate, months, "declining");
            let (_, tot_flt, int_flt, _) = loan_schedule(p, rate, months, "flat");
            json!({
                "method": method,
                "monthly_payment": round2(monthly),
                "first_month_payment": round2(first),
                "last_month_payment": round2(last),
                "total_payment": round2(total),
                "total_interest": round2(total_int),
                "principal": round2(p),
                "interest_percent": if total > 0.0 { round2(total_int / total * 100.0) } else { 0.0 },
                "principal_percent": if total > 0.0 { round2(p / total * 100.0) } else { 100.0 },
                "months": months,
                "rate": rate,
                "comparison": {
                    "annuity": {"total_payment": round2(tot_ann), "total_interest": round2(int_ann)},
                    "declining": {"total_payment": round2(tot_dec), "total_interest": round2(int_dec)},
                    "flat": {"total_payment": round2(tot_flt), "total_interest": round2(int_flt)}
                },
                "schedule": schedule
            })
        }
        "mortgage-calculator" => {
            let has_price = input.get("price").is_some() || input.get("home_price").is_some();
            let (home_price, down_payment, loan_amount) = if has_price {
                let hp = num(input, &["price", "home_price"], 0.0);
                let dp = if input.get("down_payment").is_some() {
                    num(input, &["down_payment"], 0.0).clamp(0.0, hp)
                } else {
                    let dp_pct = num(
                        input,
                        &["down_percent", "down_payment_percent", "down"],
                        30.0,
                    )
                    .clamp(0.0, 100.0);
                    hp * dp_pct / 100.0
                };
                (hp, dp, (hp - dp).max(0.0))
            } else {
                let loan = num(input, &["principal", "amount", "loan", "p"], 0.0);
                (loan, 0.0, loan)
            };
            let rate = num(input, &["rate", "annual_rate", "interest", "r"], 0.0);
            let months_f = if input.get("months").is_some() || input.get("term").is_some() {
                num(input, &["months", "term"], 0.0)
            } else {
                num(input, &["years", "n"], 20.0) * 12.0
            };
            if loan_amount <= 0.0 || months_f <= 0.0 {
                return Err(ToolError::field(
                    "price",
                    "loan amount and term must be > 0",
                ));
            }
            let months = (months_f.round() as usize).clamp(1, 600);
            let method = str_field(input, &["method"]).unwrap_or("declining");
            let monthly_fee = num(input, &["monthly_fee", "fee"], 0.0).max(0.0);
            let (monthly, total_loan_pay, total_int, schedule) =
                loan_schedule(loan_amount, rate, months, method);
            let first_with_fee = schedule
                .first()
                .and_then(|r| r["payment"].as_f64())
                .unwrap_or(monthly)
                + monthly_fee;
            let last_with_fee = schedule
                .last()
                .and_then(|r| r["payment"].as_f64())
                .unwrap_or(monthly)
                + monthly_fee;
            let total_fees = monthly_fee * months as f64;
            let total_ownership = down_payment + total_loan_pay + total_fees;

            let mut yearly = Vec::new();
            for (yi, chunk) in schedule.chunks(12).enumerate() {
                let y_pay: f64 = chunk.iter().filter_map(|r| r["payment"].as_f64()).sum();
                let y_prin: f64 = chunk.iter().filter_map(|r| r["principal"].as_f64()).sum();
                let y_int: f64 = chunk.iter().filter_map(|r| r["interest"].as_f64()).sum();
                let end_bal = chunk
                    .last()
                    .and_then(|r| r["balance"].as_f64())
                    .unwrap_or(0.0);
                yearly.push(json!({
                    "year": yi + 1,
                    "payment": round2(y_pay + monthly_fee * chunk.len() as f64),
                    "principal": round2(y_prin),
                    "interest": round2(y_int),
                    "balance": round2(end_bal)
                }));
            }
            json!({
                "home_price": round2(home_price),
                "down_payment": round2(down_payment),
                "down_percent": if home_price > 0.0 { round2(down_payment / home_price * 100.0) } else { 0.0 },
                "loan_amount": round2(loan_amount),
                "method": method,
                "months": months,
                "years": round2(months as f64 / 12.0),
                "rate": rate,
                "monthly_fee": round2(monthly_fee),
                "monthly_payment": round2(monthly + monthly_fee),
                "first_month_payment": round2(first_with_fee),
                "last_month_payment": round2(last_with_fee),
                "total_payment": round2(total_loan_pay + total_fees),
                "total_interest": round2(total_int),
                "total_ownership_cost": round2(total_ownership),
                "suggested_min_income": round2(first_with_fee / 0.40),
                "yearly_schedule": yearly,
                "schedule": schedule
            })
        }
        "compound-interest-calculator" => {
            let p = num(input, &["principal", "p"], 0.0);
            let rate = num(input, &["rate", "r"], 0.0);
            let years = num(input, &["years", "n"], 0.0).max(0.0);
            let per_year = num(input, &["compound", "times"], 1.0).max(1.0);
            let monthly = num(input, &["monthly", "contribution", "c"], 0.0).max(0.0);
            let y_count = (years.round() as usize).clamp(0, 100);
            let r_nom = pct(rate);
            let ear = (1.0 + r_nom / per_year).powf(per_year) - 1.0;
            let monthly_eff = (1.0 + ear).powf(1.0 / 12.0) - 1.0;

            let mut bal = p;
            let mut contributed = p;
            let mut yearly_table = Vec::new();
            for y in 1..=y_count {
                if monthly > 0.0 {
                    for _ in 0..12 {
                        bal = (bal + monthly) * (1.0 + monthly_eff);
                        contributed += monthly;
                    }
                } else {
                    bal *= (1.0 + r_nom / per_year).powf(per_year);
                }
                yearly_table.push(json!({
                    "year": y,
                    "contributed": round2(contributed),
                    "balance": round2(bal),
                    "interest": round2(bal - contributed)
                }));
            }
            if y_count == 0 && years > 0.0 {
                bal = p * (1.0 + r_nom / per_year).powf(per_year * years);
            }
            json!({
                "amount": round2(bal),
                "contributed": round2(contributed),
                "interest": round2(bal - contributed),
                "ear_percent": round4(ear * 100.0),
                "multiple": if contributed > 0.0 { round2(bal / contributed) } else { 0.0 },
                "yearly_table": yearly_table
            })
        }
        "simple-interest-calculator" => {
            let p = num(input, &["principal", "p"], 0.0);
            let rate = num(input, &["rate", "r"], 0.0);
            let unit = str_field(input, &["unit"]).unwrap_or(if input.get("days").is_some() {
                "days"
            } else if input.get("months").is_some() {
                "months"
            } else {
                "years"
            });
            let years = match unit {
                "days" => num(input, &["days", "term", "n"], 0.0) / 365.0,
                "months" => num(input, &["months", "term", "n"], 0.0) / 12.0,
                _ => num(input, &["years", "term", "n"], 0.0),
            };
            let interest = p * pct(rate) * years;
            json!({
                "interest": round2(interest),
                "total": round2(p + interest),
                "unit": unit,
                "years_equivalent": round4(years),
                "daily_interest": round2(p * pct(rate) / 365.0),
                "monthly_interest": round2(p * pct(rate) / 12.0)
            })
        }
        "sip-calculator" => {
            let pmt = num(input, &["monthly", "payment", "pmt"], 0.0);
            let rate = num(input, &["rate", "r"], 0.0);
            let months_f = if input.get("months").is_some() || input.get("n").is_some() {
                num(input, &["months", "n"], 0.0)
            } else {
                num(input, &["years"], 0.0) * 12.0
            };
            let months = (months_f.round() as usize).clamp(0, 1200);
            let step_up = num(input, &["step_up", "annual_increase"], 0.0);
            let annuity_due = str_field(input, &["timing"]).unwrap_or("start") != "end";
            let r = pct(rate) / 12.0;

            let mut bal = 0.0;
            let mut cur_pmt = pmt;
            let mut contributed = 0.0;
            let mut yearly_table = Vec::new();
            for m in 1..=months {
                if m > 1 && (m - 1) % 12 == 0 && step_up != 0.0 {
                    cur_pmt *= 1.0 + pct(step_up);
                }
                if annuity_due {
                    bal = (bal + cur_pmt) * (1.0 + r);
                } else {
                    bal = bal * (1.0 + r) + cur_pmt;
                }
                contributed += cur_pmt;
                if m % 12 == 0 || m == months {
                    yearly_table.push(json!({
                        "year": m.div_ceil(12),
                        "month": m,
                        "monthly_pmt": round2(cur_pmt),
                        "contributed": round2(contributed),
                        "future_value": round2(bal),
                        "interest": round2(bal - contributed)
                    }));
                }
            }
            json!({
                "future_value": round2(bal),
                "contributed": round2(contributed),
                "interest": round2(bal - contributed),
                "multiple": if contributed > 0.0 { round2(bal / contributed) } else { 0.0 },
                "timing": if annuity_due { "start" } else { "end" },
                "yearly_table": yearly_table
            })
        }
        "cagr-calculator" => {
            let start = num(input, &["start", "begin"], 0.0);
            let end = num(input, &["end", "final"], 0.0);
            let years = num(input, &["years", "n"], 0.0);
            if start <= 0.0 || end < 0.0 || years <= 0.0 {
                return Err(ToolError::field(
                    "start",
                    "start > 0, end >= 0, and years > 0 are required",
                ));
            }
            let cagr = (end / start).powf(1.0 / years) - 1.0;
            let total_growth = (end - start) / start * 100.0;
            json!({
                "cagr": round2(cagr * 100.0),
                "multiple": round2(end / start),
                "total_growth_percent": round2(total_growth),
                "arithmetic_avg_percent": round2(total_growth / years)
            })
        }
        "inflation-calculator" => {
            let p = num(input, &["amount", "present"], 0.0);
            let rate = num(input, &["rate"], 0.0);
            let years = num(input, &["years"], 0.0).max(0.0);
            let r = pct(rate);
            let fv = p * (1.0 + r).powf(years);
            let purchasing_power = if (1.0 + r).powf(years) != 0.0 {
                p / (1.0 + r).powf(years)
            } else {
                0.0
            };
            let eroded = p - purchasing_power;
            let eroded_pct = if p > 0.0 { eroded / p * 100.0 } else { 0.0 };
            let y_cnt = (years.round() as usize).clamp(0, 100);
            let yearly_table: Vec<Value> = (1..=y_cnt)
                .map(|y| {
                    let f = p * (1.0 + r).powi(y as i32);
                    let pp = p / (1.0 + r).powi(y as i32);
                    json!({"year": y, "future_equivalent": round2(f), "purchasing_power": round2(pp)})
                })
                .collect();
            json!({
                "future_value": round2(fv),
                "purchasing_power": round2(purchasing_power),
                "eroded_value": round2(eroded),
                "lost_value": round2(eroded),
                "eroded_percent": round2(eroded_pct),
                "yearly_table": yearly_table
            })
        }
        "rule-of-72-calculator" => {
            let rate = num(input, &["rate"], 0.0);
            if rate <= 0.0 {
                return Err(ToolError::field("rate", "interest rate must be > 0"));
            }
            let base = (1.0 + pct(rate)).ln();
            json!({
                "years": round2(72.0 / rate),
                "rule_70": round2(70.0 / rate),
                "exact_years": round2((2.0_f64).ln() / base),
                "quadruple_years": round2((4.0_f64).ln() / base),
                "octuple_years": round2((8.0_f64).ln() / base)
            })
        }
        "savings-goal-calculator" => {
            let goal = num(input, &["goal", "target"], 0.0);
            let current = num(input, &["current", "initial"], 0.0).max(0.0);
            let rate = num(input, &["rate"], 0.0);
            let r = pct(rate) / 12.0;
            let mode = str_field(input, &["mode"]).unwrap_or(
                if input.get("monthly").is_some() && input.get("months").is_none() {
                    "duration"
                } else {
                    "monthly"
                },
            );
            if mode == "duration" {
                let pmt = num(input, &["monthly", "payment"], 0.0);
                if pmt <= 0.0 && current < goal {
                    return Err(ToolError::field(
                        "monthly",
                        "monthly contribution must be > 0",
                    ));
                }
                let mut bal = current;
                let mut months = 0usize;
                let mut contributed = current;
                while bal < goal && months < 1200 {
                    bal = (bal + pmt) * (1.0 + r);
                    contributed += pmt;
                    months += 1;
                }
                json!({
                    "mode": "duration",
                    "months": months,
                    "years": round2(months as f64 / 12.0),
                    "monthly_saving": round2(pmt),
                    "total_contributed": round2(contributed),
                    "interest_earned": round2((bal - contributed).max(0.0))
                })
            } else {
                let months = num(input, &["months"], 0.0);
                if months <= 0.0 {
                    return Err(ToolError::field("months", "number of months must be > 0"));
                }
                let fv_cur = current * (1.0 + r).powf(months);
                let needed = (goal - fv_cur).max(0.0);
                let pmt = if r == 0.0 {
                    needed / months
                } else {
                    needed * r / ((1.0 + r).powf(months) - 1.0)
                };
                let contributed = current + pmt * months;
                json!({
                    "mode": "monthly",
                    "monthly_saving": round2(pmt),
                    "daily_saving": round2(pmt / 30.0),
                    "months": months,
                    "total_contributed": round2(contributed),
                    "interest_earned": round2((goal - contributed).max(0.0))
                })
            }
        }
        "roi-calculator" => {
            let cost = num(input, &["cost", "investment"], 0.0);
            let gain = num(input, &["gain", "revenue", "return"], 0.0);
            let years = num(input, &["years"], 0.0);
            if cost <= 0.0 {
                return Err(ToolError::field("cost", "investment cost must be > 0"));
            }
            let profit = gain - cost;
            let roi = profit / cost * 100.0;
            let multiple = gain / cost;
            let annualized = if years > 0.0 && multiple >= 0.0 {
                Some(round2((multiple.powf(1.0 / years) - 1.0) * 100.0))
            } else {
                None
            };
            json!({
                "roi": round2(roi),
                "profit": round2(profit),
                "multiple": round2(multiple),
                "annualized_roi": annualized
            })
        }
        "vat-calculator" => {
            let amount = num(input, &["amount", "price"], 0.0);
            let rate = num(input, &["rate"], 10.0);
            let inclusive = bool_or(input, "inclusive", false);
            let (net, vat, total) = if inclusive {
                let net = amount / (1.0 + pct(rate));
                (net, amount - net, amount)
            } else {
                let vat = amount * pct(rate);
                (amount, vat, amount + vat)
            };
            json!({
                "net": round2(net),
                "vat": round2(vat),
                "total": round2(total),
                "rate": rate,
                "inclusive": inclusive,
                "amount_in_words": vn_words_amount_str(total, "VND", true)
            })
        }
        "freelance-rate-calculator" => {
            let monthly_income = num(
                input,
                &["monthly_income", "target_income", "income"],
                30_000_000.0,
            )
            .max(0.0);
            let monthly_expenses = num(
                input,
                &["monthly_expenses", "overhead", "expenses"],
                3_000_000.0,
            )
            .max(0.0);
            let hours_per_week = num(
                input,
                &["billable_hours_per_week", "hours_per_week", "hours"],
                25.0,
            )
            .max(1.0);
            let billable_weeks = if input.get("billable_weeks").is_some() {
                num(input, &["billable_weeks"], 48.0).clamp(1.0, 52.0)
            } else {
                let vac = num(input, &["vacation_weeks", "weeks_off"], 4.0).clamp(0.0, 51.0);
                52.0 - vac
            };
            let tax = num(input, &["tax_percent", "tax"], 10.0).clamp(0.0, 90.0);
            let buffer = num(input, &["buffer_percent", "buffer"], 15.0).clamp(0.0, 200.0);
            let project_hours = num(input, &["project_hours"], 40.0).max(0.0);

            let annual_net_needed = (monthly_income + monthly_expenses) * 12.0;
            let annual_gross_needed = (annual_net_needed / (1.0 - pct(tax))) * (1.0 + pct(buffer));
            let annual_billable_hours = hours_per_week * billable_weeks;
            let hourly_rate = annual_gross_needed / annual_billable_hours;
            let daily_rate = hourly_rate * (hours_per_week / 5.0).max(1.0);
            let monthly_gross_needed = annual_gross_needed / 12.0;
            json!({
                "hourly_rate": round2(hourly_rate),
                "daily_rate": round2(daily_rate),
                "monthly_gross_needed": round2(monthly_gross_needed),
                "annual_gross_needed": round2(annual_gross_needed),
                "annual_billable_hours": round2(annual_billable_hours),
                "project_rate": round2(hourly_rate * project_hours),
                "tax_percent": tax,
                "buffer_percent": buffer
            })
        }
        "discount-calculator" => {
            let price = num(input, &["price"], 0.0);
            let d1 = num(input, &["discount", "percent", "d1"], 0.0);
            let d2 = num(input, &["discount2", "extra_discount", "d2"], 0.0);
            let voucher = num(input, &["voucher", "off"], 0.0).max(0.0);
            let after_d1 = price * (1.0 - pct(d1));
            let after_d2 = after_d1 * (1.0 - pct(d2));
            let sale = (after_d2 - voucher).max(0.0);
            let saved = (price - sale).max(0.0);
            let eff_pct = if price > 0.0 {
                saved / price * 100.0
            } else {
                0.0
            };
            json!({
                "sale_price": round2(sale),
                "saved": round2(saved),
                "intermediate_price": round2(after_d1),
                "effective_discount_percent": round2(eff_pct)
            })
        }
        "tip-calculator" => {
            let bill = num(input, &["bill", "amount", "total"], 0.0);
            let tip_pct = num(input, &["tip", "tip_percent", "percent"], 10.0);
            let people = num(input, &["people", "split"], 1.0).max(1.0);
            let rounding = num(input, &["rounding"], 0.0);
            let tip_amt = bill * pct(tip_pct);
            let total = bill + tip_amt;
            let raw_per = total / people;
            let per = if rounding > 0.0 {
                (raw_per / rounding).ceil() * rounding
            } else {
                raw_per
            };
            json!({
                "tip": round2(tip_amt),
                "tip_per_person": round2(tip_amt / people),
                "total": round2(total),
                "per_person": round2(per)
            })
        }
        "bill-splitter" => {
            let tip_pct = num(input, &["tip_percent", "tip"], 0.0);
            let vat_pct = num(input, &["vat_percent", "vat", "tax_percent"], 0.0);
            let svc_pct = num(input, &["service_percent", "service"], 0.0);
            let shipping = num(input, &["shipping"], 0.0).max(0.0);
            let discount = num(input, &["discount", "voucher"], 0.0).max(0.0);
            let rounding = num(input, &["rounding"], 0.0);

            if let Some(items_arr) = input.get("items").and_then(Value::as_array) {
                if items_arr.iter().any(|it| {
                    it.get("owners").is_some()
                        || it.get("people").is_some()
                        || it.get("person").is_some()
                }) {
                    let mut map = std::collections::BTreeMap::<String, f64>::new();
                    let mut subtotal = 0.0;
                    for it in items_arr {
                        let price =
                            num(it, &["price", "amount"], 0.0) * num(it, &["qty", "quantity"], 1.0);
                        subtotal += price;
                        let owners: Vec<String> = if let Some(arr) = it
                            .get("owners")
                            .or_else(|| it.get("people"))
                            .and_then(Value::as_array)
                        {
                            arr.iter()
                                .filter_map(Value::as_str)
                                .map(ToOwned::to_owned)
                                .collect()
                        } else if let Some(p) = str_field(it, &["person", "owner"]) {
                            vec![p.to_owned()]
                        } else {
                            vec!["Chung".to_owned()]
                        };
                        let share = price / owners.len().max(1) as f64;
                        for o in owners {
                            *map.entry(o).or_insert(0.0) += share;
                        }
                    }
                    let base = (subtotal - discount).max(0.0);
                    let total =
                        base * (1.0 + pct(svc_pct) + pct(vat_pct) + pct(tip_pct)) + shipping;
                    let mult = if subtotal > 0.0 {
                        total / subtotal
                    } else {
                        1.0
                    };
                    let breakdown: Vec<Value> = map
                        .into_iter()
                        .map(|(name, sub)| {
                            let s = sub * mult;
                            let r = if rounding > 0.0 {
                                (s / rounding).ceil() * rounding
                            } else {
                                s
                            };
                            json!({"name": name, "subtotal": round2(sub), "total": round2(r)})
                        })
                        .collect();
                    return Ok(ToolOutput::json(json!({
                        "mode": "per-person-items",
                        "subtotal": round2(subtotal),
                        "total": round2(total),
                        "people": breakdown.len(),
                        "breakdown": breakdown
                    })));
                }
            }

            let bill = num(input, &["bill", "amount", "total"], 0.0);
            let people = num(input, &["people", "split"], 1.0).max(1.0);
            let after_disc = (bill - discount).max(0.0);
            let service = after_disc * pct(svc_pct);
            let vat = after_disc * pct(vat_pct);
            let tip = after_disc * pct(tip_pct);
            let total = after_disc + service + vat + tip + shipping;
            let raw_per = total / people;
            let per = if rounding > 0.0 {
                (raw_per / rounding).ceil() * rounding
            } else {
                raw_per
            };
            let remainder = per * people - total;
            json!({
                "mode": "equal",
                "bill": round2(bill),
                "discount": round2(discount),
                "service": round2(service),
                "vat": round2(vat),
                "tip": round2(tip),
                "shipping": round2(shipping),
                "total": round2(total),
                "people": people,
                "per_person": round2(per),
                "remainder": round2(remainder)
            })
        }
        "compare-unit-price" => {
            let per = num(input, &["per"], 1.0).max(0.0001);
            let mut units: Vec<(usize, f64, f64, f64)> = Vec::new();
            if let Some(arr) = input.get("items").and_then(Value::as_array) {
                for (i, it) in arr.iter().enumerate() {
                    let q = num(it, &["qty", "quantity"], 0.0);
                    let p = num(it, &["price"], 0.0);
                    if q > 0.0 {
                        units.push((i + 1, q, p, p / q * per));
                    }
                }
            }
            if units.is_empty() {
                for (idx, (qk, pk)) in [
                    (&["qty1", "quantity1"][..], &["price1"][..]),
                    (&["qty2", "quantity2"][..], &["price2"][..]),
                    (&["qty3", "quantity3"][..], &["price3"][..]),
                ]
                .iter()
                .enumerate()
                {
                    let q = num(input, qk, 0.0);
                    let p = num(input, pk, 0.0);
                    if q > 0.0 {
                        units.push((idx + 1, q, p, p / q * per));
                    }
                }
            }
            if units.len() < 2 {
                return Err(ToolError::field(
                    "qty1",
                    "at least 2 items with quantity > 0 are required",
                ));
            }
            let min_u = units.iter().map(|x| x.3).fold(f64::INFINITY, f64::min);
            let max_u = units.iter().map(|x| x.3).fold(0.0_f64, f64::max);
            let best_idx = units
                .iter()
                .filter(|x| (x.3 - min_u).abs() < 1e-9)
                .map(|x| x.0)
                .collect::<Vec<_>>();
            let cheaper = if best_idx.len() == units.len() {
                "equal".to_owned()
            } else {
                best_idx[0].to_string()
            };
            let savings_pct = if max_u > 0.0 {
                (max_u - min_u) / max_u * 100.0
            } else {
                0.0
            };
            json!({
                "unit1": round2(units[0].3),
                "unit2": round2(units[1].3),
                "unit3": units.get(2).map(|x| round2(x.3)),
                "cheaper": cheaper,
                "savings_percent": round2(savings_pct),
                "per": per
            })
        }
        "fuel-cost-calculator" => {
            let distance = num(input, &["distance", "km"], 0.0).max(0.0);
            let consumption = num(input, &["consumption", "l_per_100km"], 0.0).max(0.0);
            let price = num(input, &["price", "fuel_price"], 0.0).max(0.0);
            let round_trip = bool_or(input, "round_trip", false);
            let tolls = num(input, &["tolls", "parking"], 0.0).max(0.0);
            let people = num(input, &["people"], 1.0).max(1.0);
            let total_km = if round_trip { distance * 2.0 } else { distance };
            let liters = total_km * consumption / 100.0;
            let fuel_cost = liters * price;
            let total_cost = fuel_cost + tolls;
            json!({
                "distance_km": total_km,
                "liters": round2(liters),
                "cost": round2(fuel_cost),
                "tolls": round2(tolls),
                "total_cost": round2(total_cost),
                "per_person": round2(total_cost / people),
                "cost_per_km": if total_km > 0.0 { round2(total_cost / total_km) } else { 0.0 }
            })
        }
        "profit-margin-calculator" => {
            let revenue = num(input, &["revenue"], 0.0);
            let cost = num(input, &["cost", "cogs"], 0.0);
            let opex = num(input, &["opex", "operating_expenses"], 0.0);
            let tax_pct = num(input, &["tax", "cit"], 0.0);
            if revenue == 0.0 {
                return Err(ToolError::field("revenue", "doanh thu > 0"));
            }
            let gross_profit = revenue - cost;
            let op_profit = gross_profit - opex;
            let net_profit = if op_profit > 0.0 {
                op_profit * (1.0 - pct(tax_pct))
            } else {
                op_profit
            };
            json!({
                "profit": round2(gross_profit),
                "margin": round2(gross_profit / revenue * 100.0),
                "operating_profit": round2(op_profit),
                "operating_margin": round2(op_profit / revenue * 100.0),
                "net_profit": round2(net_profit),
                "net_margin": round2(net_profit / revenue * 100.0),
                "markup": if cost > 0.0 { round2(gross_profit / cost * 100.0) } else { 0.0 }
            })
        }
        "break-even-calculator" => {
            let fixed = num(input, &["fixed", "fixed_cost"], 0.0);
            let price = num(input, &["price"], 0.0);
            let variable = num(input, &["variable", "variable_cost"], 0.0);
            let target = num(input, &["target", "target_profit"], 0.0).max(0.0);
            if price <= variable {
                return Err(ToolError::field(
                    "price",
                    "price must be greater than variable cost",
                ));
            }
            let cm = price - variable;
            let units = (fixed / cm).ceil();
            let target_units = ((fixed + target) / cm).ceil();
            json!({
                "units": units,
                "revenue": round2(fixed / cm * price),
                "target_units": target_units,
                "target_revenue": round2((fixed + target) / cm * price),
                "contribution_margin": round2(cm),
                "contribution_ratio": round2(cm / price * 100.0),
                "daily_units": round2(units / 30.0)
            })
        }
        "roas-calculator" => {
            let revenue = num(input, &["revenue"], 0.0);
            let spend = num(input, &["spend", "cost"], 0.0);
            let gross_margin = num(input, &["margin", "gross_margin"], 0.0);
            if spend == 0.0 {
                return Err(ToolError::field("spend", "spend must be > 0"));
            }
            let roas = revenue / spend;
            let acos = if revenue > 0.0 {
                spend / revenue * 100.0
            } else {
                0.0
            };
            let be_roas = if gross_margin > 0.0 {
                Some(round2(100.0 / gross_margin))
            } else {
                None
            };
            let net_profit = if gross_margin > 0.0 {
                revenue * pct(gross_margin) - spend
            } else {
                revenue - spend
            };
            json!({
                "roas": round2(roas),
                "percent": round2(roas * 100.0),
                "acos": round2(acos),
                "breakeven_roas": be_roas,
                "net_profit": round2(net_profit)
            })
        }
        "markup-calculator" => {
            let cost = num(input, &["cost"], 0.0);
            if cost <= 0.0 {
                return Err(ToolError::field("cost", "cost must be > 0"));
            }
            let mode = str_field(input, &["mode"]).unwrap_or(if input.get("markup").is_some() {
                "from_markup"
            } else if input.get("margin").is_some() {
                "from_margin"
            } else {
                "from_price"
            });
            let (price, markup, margin) = match mode {
                "from_markup" => {
                    let mk = num(input, &["markup"], 0.0);
                    let pr = cost * (1.0 + pct(mk));
                    let mg = if pr > 0.0 {
                        (pr - cost) / pr * 100.0
                    } else {
                        0.0
                    };
                    (pr, mk, mg)
                }
                "from_margin" => {
                    let mg = num(input, &["margin"], 0.0);
                    if mg >= 100.0 {
                        return Err(ToolError::field("margin", "profit margin must be < 100%"));
                    }
                    let pr = cost / (1.0 - pct(mg));
                    let mk = (pr - cost) / cost * 100.0;
                    (pr, mk, mg)
                }
                _ => {
                    let pr = num(input, &["price"], 0.0);
                    let mk = (pr - cost) / cost * 100.0;
                    let mg = if pr > 0.0 {
                        (pr - cost) / pr * 100.0
                    } else {
                        0.0
                    };
                    (pr, mk, mg)
                }
            };
            json!({
                "mode": mode,
                "cost": round2(cost),
                "price": round2(price),
                "price_with_vat10": round2(price * 1.10),
                "profit": round2(price - cost),
                "markup": round2(markup),
                "margin": round2(margin)
            })
        }
        "commission-calculator" => {
            let amount = num(input, &["amount", "revenue"], 0.0);
            let rate = num(input, &["rate"], 0.0);
            let quota = num(input, &["quota"], 0.0);
            let rate2 = num(input, &["rate2"], rate);
            let base_salary = num(input, &["base", "base_salary"], 0.0);
            let commission = if quota > 0.0 && amount > quota {
                quota * pct(rate) + (amount - quota) * pct(rate2)
            } else {
                amount * pct(rate)
            };
            json!({
                "commission": round2(commission),
                "base_salary": round2(base_salary),
                "total_income": round2(base_salary + commission),
                "effective_rate": if amount > 0.0 { round2(commission / amount * 100.0) } else { 0.0 }
            })
        }
        "conversion-rate-calculator" => {
            let conversions = num(input, &["conversions"], 0.0);
            let visitors = num(input, &["visitors", "total"], 0.0);
            let aov = num(input, &["aov"], 0.0);
            if visitors == 0.0 {
                return Err(ToolError::field("visitors", "total must be > 0"));
            }
            let rate = conversions / visitors * 100.0;
            json!({
                "rate": round2(rate),
                "non_conversion_percent": round2(100.0 - rate),
                "visits_per_conversion": if conversions > 0.0 { round2(visitors / conversions) } else { 0.0 },
                "estimated_revenue": round2(conversions * aov),
                "revenue_per_visitor": round2(conversions * aov / visitors)
            })
        }
        "cpc-calculator" => {
            let mode = str_field(input, &["mode"]).unwrap_or(
                if input.get("cpc").is_some() && input.get("cost").is_none() {
                    "budget"
                } else if input.get("cpc").is_some() && input.get("clicks").is_none() {
                    "clicks"
                } else {
                    "cpc"
                },
            );
            match mode {
                "budget" => {
                    let cpc = num(input, &["cpc"], 0.0);
                    let clicks = num(input, &["clicks"], 0.0);
                    json!({"mode": "budget", "cost": round2(cpc * clicks), "cpc": round2(cpc), "clicks": clicks})
                }
                "clicks" => {
                    let cost = num(input, &["cost", "spend"], 0.0);
                    let cpc = num(input, &["cpc"], 0.0);
                    if cpc <= 0.0 {
                        return Err(ToolError::field("cpc", "cpc > 0"));
                    }
                    json!({"mode": "clicks", "clicks": round2(cost / cpc), "cpc": round2(cpc), "cost": round2(cost)})
                }
                _ => {
                    let cost = num(input, &["cost", "spend"], 0.0);
                    let clicks = num(input, &["clicks"], 0.0);
                    if clicks == 0.0 {
                        return Err(ToolError::field("clicks", "clicks > 0"));
                    }
                    let cpc = cost / clicks;
                    json!({"mode": "cpc", "cpc": round2(cpc), "clicks_per_million": if cpc > 0.0 { round2(1_000_000.0 / cpc) } else { 0.0 }})
                }
            }
        }
        "cpm-calculator" => {
            let mode = str_field(input, &["mode"]).unwrap_or("cpm");
            match mode {
                "budget" => {
                    let cpm = num(input, &["cpm"], 0.0);
                    let imp = num(input, &["impressions"], 0.0);
                    json!({"mode": "budget", "cost": round2(cpm * imp / 1000.0), "cpm": round2(cpm)})
                }
                "impressions" => {
                    let cost = num(input, &["cost", "spend"], 0.0);
                    let cpm = num(input, &["cpm"], 0.0);
                    if cpm <= 0.0 {
                        return Err(ToolError::field("cpm", "cpm > 0"));
                    }
                    json!({"mode": "impressions", "impressions": round2(cost / cpm * 1000.0), "cpm": round2(cpm)})
                }
                _ => {
                    let cost = num(input, &["cost", "spend"], 0.0);
                    let imp = num(input, &["impressions"], 0.0);
                    if imp == 0.0 {
                        return Err(ToolError::field("impressions", "impressions > 0"));
                    }
                    json!({"mode": "cpm", "cpm": round2(cost / imp * 1000.0), "cost_per_impression": round4(cost / imp)})
                }
            }
        }
        "ctr-calculator" => {
            let clicks = num(input, &["clicks"], 0.0);
            let imp = num(input, &["impressions"], 0.0);
            let cost = num(input, &["cost", "spend"], 0.0);
            if imp == 0.0 {
                return Err(ToolError::field("impressions", "impressions > 0"));
            }
            json!({
                "ctr": round2(clicks / imp * 100.0),
                "impressions_per_click": if clicks > 0.0 { round2(imp / clicks) } else { 0.0 },
                "cpc": if cost > 0.0 && clicks > 0.0 { Some(round2(cost / clicks)) } else { None },
                "cpm": if cost > 0.0 { Some(round2(cost / imp * 1000.0)) } else { None }
            })
        }
        "revenue-forecast-calculator" => {
            let current = if input.get("price").is_some() && input.get("units").is_some() {
                num(input, &["price"], 0.0) * num(input, &["units"], 0.0)
            } else {
                num(input, &["current", "revenue"], 0.0)
            };
            let growth = num(input, &["growth", "rate"], 0.0);
            let periods = num(input, &["periods", "months"], 12.0).max(0.0);
            let cogs_pct = num(input, &["cogs_percent"], 0.0).clamp(0.0, 100.0);
            let p_cnt = (periods.round() as usize).clamp(0, 120);
            let mut cum = 0.0;
            let mut monthly_table = Vec::new();
            for m in 1..=p_cnt {
                let rev = current * (1.0 + pct(growth)).powi(m as i32);
                cum += rev;
                monthly_table.push(json!({
                    "month": m,
                    "revenue": round2(rev),
                    "gross_profit": round2(rev * (1.0 - pct(cogs_pct))),
                    "cumulative_revenue": round2(cum)
                }));
            }
            let forecast = current * (1.0 + pct(growth)).powf(periods);
            json!({
                "forecast": round2(forecast),
                "cumulative_revenue": round2(cum),
                "cumulative_gross_profit": round2(cum * (1.0 - pct(cogs_pct))),
                "monthly_table": monthly_table
            })
        }
        _ => return Err(ToolError::field("slug", "unsupported finance handler")),
    };
    Ok(ToolOutput::json(out))
}
