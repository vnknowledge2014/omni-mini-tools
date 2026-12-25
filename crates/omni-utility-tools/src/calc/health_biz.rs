//! Health (BMI Asian/WHO, Calorie TDEE/macros, Running Pace + Riegel) & Screen Resolution calculators.

use super::{num, reduce, round2};
use crate::common::*;
use omni_utility_core::{Result, ToolError, ToolOutput};
use serde_json::{json, Value};

fn parse_pace_duration_mins(raw: &str) -> Option<f64> {
    let parts: Vec<&str> = raw.trim().split(':').collect();
    match parts.len() {
        1 => parts[0].trim().replace(',', ".").parse::<f64>().ok(),
        2 => {
            let m: f64 = parts[0].trim().parse().ok()?;
            let s: f64 = parts[1].trim().parse().ok()?;
            Some(m + s / 60.0)
        }
        3 => {
            let h: f64 = parts[0].trim().parse().ok()?;
            let m: f64 = parts[1].trim().parse().ok()?;
            let s: f64 = parts[2].trim().parse().ok()?;
            Some(h * 60.0 + m + s / 60.0)
        }
        _ => None,
    }
}

fn fmt_mmss(mins: f64) -> String {
    let total_secs = (mins * 60.0).round() as u64;
    let h = total_secs / 3600;
    let m = (total_secs % 3600) / 60;
    let s = total_secs % 60;
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

pub fn run(slug: &str, input: &Value) -> Result<ToolOutput> {
    let out = match slug {
        "bmi-calculator" => {
            let w = num(input, &["weight", "kg"], 0.0);
            let h_cm = num(input, &["height", "cm"], 0.0);
            let h = h_cm / 100.0;
            if w <= 0.0 || h <= 0.0 {
                return Err(ToolError::field("height", "cân nặng và chiều cao phải > 0"));
            }
            let bmi = w / (h * h);
            let scale = str_field(input, &["scale", "standard"])
                .unwrap_or("asian")
                .trim()
                .to_ascii_lowercase();
            let is_asian = scale != "who";
            let (label, min_bmi, max_bmi) = if is_asian {
                let lbl = if bmi < 18.5 {
                    "thiếu cân"
                } else if bmi < 23.0 {
                    "bình thường"
                } else if bmi < 25.0 {
                    "thừa cân"
                } else if bmi < 30.0 {
                    "béo phì độ I"
                } else {
                    "béo phì độ II"
                };
                (lbl, 18.5, 22.9)
            } else {
                let lbl = if bmi < 18.5 {
                    "thiếu cân"
                } else if bmi < 25.0 {
                    "bình thường"
                } else if bmi < 30.0 {
                    "thừa cân"
                } else if bmi < 35.0 {
                    "béo phì độ I"
                } else if bmi < 40.0 {
                    "béo phì độ II"
                } else {
                    "béo phì độ III"
                };
                (lbl, 18.5, 24.9)
            };
            let min_w = min_bmi * h * h;
            let max_w = max_bmi * h * h;
            let delta = if w < min_w {
                min_w - w
            } else if w > max_w {
                max_w - w
            } else {
                0.0
            };
            json!({
                "bmi": round2(bmi),
                "label": label,
                "scale": if is_asian { "asian" } else { "who" },
                "healthy_weight_min": round2(min_w),
                "healthy_weight_max": round2(max_w),
                "weight_delta_kg": round2(delta)
            })
        }
        "daily-calorie-calculator" => {
            let w = num(input, &["weight"], 60.0).max(1.0);
            let h = num(input, &["height"], 170.0).max(50.0);
            let age = num(input, &["age"], 30.0).max(1.0);
            let sex = str_field(input, &["sex", "gender"])
                .unwrap_or("male")
                .trim()
                .to_ascii_lowercase();
            let male = matches!(sex.as_str(), "male" | "m" | "nam");
            let bmr = if male {
                10.0 * w + 6.25 * h - 5.0 * age + 5.0
            } else {
                10.0 * w + 6.25 * h - 5.0 * age - 161.0
            };
            let factor = match str_field(input, &["activity"]).unwrap_or("moderate") {
                "sedentary" => 1.2,
                "light" => 1.375,
                "active" => 1.725,
                "very" => 1.9,
                _ => 1.55,
            };
            let tdee = bmr * factor;
            json!({
                "bmr": round2(bmr),
                "tdee": round2(tdee),
                "mild_loss": round2((tdee - 275.0).max(1200.0)),
                "weight_loss": round2((tdee - 550.0).max(1200.0)),
                "mild_gain": round2(tdee + 275.0),
                "weight_gain": round2(tdee + 550.0),
                "protein_grams": round2(w * 1.6)
            })
        }
        "running-pace-calculator" => {
            let distance = num(input, &["distance", "km"], 0.0);
            let mins_from_str =
                str_field(input, &["time", "duration"]).and_then(parse_pace_duration_mins);
            let pace_from_str = str_field(input, &["pace"]).and_then(parse_pace_duration_mins);
            let minutes = mins_from_str.unwrap_or_else(|| num(input, &["minutes", "time"], 0.0));

            let (eff_dist, eff_mins) = if distance > 0.0 && minutes > 0.0 {
                (distance, minutes)
            } else if let Some(p) = pace_from_str {
                if distance > 0.0 && p > 0.0 {
                    (distance, distance * p)
                } else {
                    return Err(ToolError::field(
                        "distance",
                        "cần quãng đường và thời gian/pace > 0",
                    ));
                }
            } else {
                return Err(ToolError::field(
                    "distance",
                    "quãng đường và thời gian phải > 0",
                ));
            };

            let pace = eff_mins / eff_dist;
            let pace_mi = pace * 1.609_344;
            let split_400m = pace * 0.4;
            let riegel = |target_km: f64| -> String {
                let t = eff_mins * (target_km / eff_dist).powf(1.06);
                fmt_mmss(t)
            };
            json!({
                "pace_min_per_km": round2(pace),
                "pace_min_per_mile": round2(pace_mi),
                "speed_kmh": round2(eff_dist / (eff_mins / 60.0)),
                "formatted": fmt_mmss(pace),
                "formatted_mile": fmt_mmss(pace_mi),
                "split_400m": fmt_mmss(split_400m),
                "total_time": fmt_mmss(eff_mins),
                "predictions": {
                    "5k": riegel(5.0),
                    "10k": riegel(10.0),
                    "half_marathon": riegel(21.0975),
                    "marathon": riegel(42.195)
                }
            })
        }
        "resolution-calculator" => {
            let w = num(input, &["width"], 1920.0).max(1.0);
            let h = num(input, &["height"], 1080.0).max(1.0);
            let inches = num(input, &["inches", "diagonal"], 24.0);
            if inches <= 0.0 {
                return Err(ToolError::field("inches", "kích thước đường chéo phải > 0"));
            }
            let ppi = (w * w + h * h).sqrt() / inches;
            let aspect = reduce(w as i64, h as i64);
            let new_w = num(input, &["new_width"], 0.0);
            let new_h = num(input, &["new_height"], 0.0);
            let scaled_h = if new_w > 0.0 {
                Some((new_w * h / w).round())
            } else {
                None
            };
            let scaled_w = if new_h > 0.0 {
                Some((new_h * w / h).round())
            } else {
                None
            };
            json!({
                "ppi": round2(ppi),
                "megapixels": round2(w * h / 1_000_000.0),
                "total_pixels": (w * h).round() as u64,
                "aspect": format!("{}:{}", aspect.0, aspect.1),
                "scaled_height": scaled_h,
                "scaled_width": scaled_w
            })
        }
        _ => {
            return Err(ToolError::field(
                "slug",
                "health/screen handler không hỗ trợ",
            ))
        }
    };
    Ok(ToolOutput::json(out))
}
