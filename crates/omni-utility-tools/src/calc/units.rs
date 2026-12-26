//! Unit conversion across all 11 categories (length, weight/mass, area, volume, speed,
//! temperature, time, bytes/data, pressure, energy, power, plus angle) including Vietnamese
//! traditional units, case-insensitive Unicode alias resolution, and full conversion table.

use super::num;
use crate::common::*;
use omni_utility_core::{Result, ToolError, ToolOutput};
use serde_json::{json, Value};

fn normalize_unit(raw: &str) -> String {
    let f = fold(raw).to_lowercase();
    let mut s = String::with_capacity(f.len());
    for c in f.chars() {
        match c {
            '°' | ' ' | '-' | '_' => {}
            '²' => s.push('2'),
            '³' => s.push('3'),
            _ => s.push(c),
        }
    }
    s
}

fn norm_group(raw: &str) -> &str {
    match raw.trim().to_ascii_lowercase().as_str() {
        "mass" | "weight" => "weight",
        "data" | "bytes" => "bytes",
        "temp" | "temperature" => "temperature",
        "length" => "length",
        "area" => "area",
        "volume" => "volume",
        "speed" => "speed",
        "time" => "time",
        "pressure" => "pressure",
        "energy" => "energy",
        "power" => "power",
        "angle" => "angle",
        _ => raw,
    }
}

fn default_pair(group: &str) -> (&'static str, &'static str) {
    match group {
        "length" => ("m", "cm"),
        "weight" => ("kg", "g"),
        "area" => ("m2", "ha"),
        "volume" => ("l", "ml"),
        "speed" => ("kmh", "mps"),
        "temperature" => ("c", "f"),
        "time" => ("h", "min"),
        "bytes" => ("mb", "mib"),
        "pressure" => ("bar", "psi"),
        "energy" => ("kcal", "kj"),
        "power" => ("kw", "hp"),
        "angle" => ("deg", "rad"),
        _ => ("m", "cm"),
    }
}

struct UnitDef {
    id: &'static str,
    label: &'static str,
    factor: f64,
    aliases: &'static [&'static str],
}

const LENGTH_UNITS: &[UnitDef] = &[
    UnitDef {
        id: "nm",
        label: "Nanometer (nm)",
        factor: 1e-9,
        aliases: &["nm", "nanomet", "nanometer"],
    },
    UnitDef {
        id: "um",
        label: "Micrometer (μm)",
        factor: 1e-6,
        aliases: &["um", "micromet", "micrometer"],
    },
    UnitDef {
        id: "mm",
        label: "Millimeter (mm)",
        factor: 0.001,
        aliases: &["mm", "milimet", "millimeter"],
    },
    UnitDef {
        id: "cm",
        label: "Centimeter (cm)",
        factor: 0.01,
        aliases: &["cm", "centimet", "phan"],
    },
    UnitDef {
        id: "dm",
        label: "Decimeter (dm)",
        factor: 0.1,
        aliases: &["dm", "tac"],
    },
    UnitDef {
        id: "m",
        label: "Meter (m)",
        factor: 1.0,
        aliases: &["m", "met", "meter", "thuoc"],
    },
    UnitDef {
        id: "km",
        label: "Kilometer (km)",
        factor: 1000.0,
        aliases: &["km", "kilomet", "kilometer"],
    },
    UnitDef {
        id: "in",
        label: "Inch (in)",
        factor: 0.0254,
        aliases: &["in", "inch", "inches"],
    },
    UnitDef {
        id: "ft",
        label: "Foot (ft)",
        factor: 0.3048,
        aliases: &["ft", "foot", "feet"],
    },
    UnitDef {
        id: "yd",
        label: "Yard (yd)",
        factor: 0.9144,
        aliases: &["yd", "yard"],
    },
    UnitDef {
        id: "mi",
        label: "Mile (mi)",
        factor: 1609.344,
        aliases: &["mi", "mile", "miles"],
    },
    UnitDef {
        id: "nmi",
        label: "Nautical mile (nmi)",
        factor: 1852.0,
        aliases: &["nmi", "haily", "nauticalmile"],
    },
    UnitDef {
        id: "thuoc_ta",
        label: "Thuoc ta (VN, 0.4 m)",
        factor: 0.4,
        aliases: &["thuocta"],
    },
    UnitDef {
        id: "dam_ta",
        label: "Dam ta (VN, 444.44 m)",
        factor: 444.444_444_4,
        aliases: &["damta"],
    },
    UnitDef {
        id: "ly",
        label: "Light-year (ly)",
        factor: 9.460_730_472_580_8e15,
        aliases: &["ly", "lightyear"],
    },
];

const WEIGHT_UNITS: &[UnitDef] = &[
    UnitDef {
        id: "mg",
        label: "Milligram (mg)",
        factor: 1e-6,
        aliases: &["mg"],
    },
    UnitDef {
        id: "g",
        label: "Gram (g)",
        factor: 0.001,
        aliases: &["g", "gam", "gram"],
    },
    UnitDef {
        id: "kg",
        label: "Kilogram (kg)",
        factor: 1.0,
        aliases: &["kg", "can", "kilogram"],
    },
    UnitDef {
        id: "t",
        label: "Metric ton (t)",
        factor: 1000.0,
        aliases: &["t", "tan", "ton", "tonne"],
    },
    UnitDef {
        id: "oz",
        label: "Ounce (oz)",
        factor: 0.028_349_523_125,
        aliases: &["oz", "ounce"],
    },
    UnitDef {
        id: "lb",
        label: "Pound (lb)",
        factor: 0.453_592_37,
        aliases: &["lb", "lbs", "pound"],
    },
    UnitDef {
        id: "st",
        label: "Stone (st)",
        factor: 6.350_293_18,
        aliases: &["st", "stone"],
    },
    UnitDef {
        id: "ct",
        label: "Carat (ct)",
        factor: 0.0002,
        aliases: &["ct", "carat"],
    },
    UnitDef {
        id: "lang",
        label: "Lang (VN, 100 g)",
        factor: 0.1,
        aliases: &["lang"],
    },
    UnitDef {
        id: "yen",
        label: "Yen (VN, 10 kg)",
        factor: 10.0,
        aliases: &["yen"],
    },
    UnitDef {
        id: "ta",
        label: "Ta (VN, 100 kg)",
        factor: 100.0,
        aliases: &["ta"],
    },
    UnitDef {
        id: "chi",
        label: "Chi gold (VN, 3.75 g)",
        factor: 0.003_75,
        aliases: &["chi", "chivang"],
    },
    UnitDef {
        id: "luong",
        label: "Luong / Cay gold (VN, 37.5 g)",
        factor: 0.0375,
        aliases: &["luong", "cay", "cayvang"],
    },
];

const AREA_UNITS: &[UnitDef] = &[
    UnitDef {
        id: "mm2",
        label: "mm²",
        factor: 1e-6,
        aliases: &["mm2", "sqmm"],
    },
    UnitDef {
        id: "cm2",
        label: "cm²",
        factor: 1e-4,
        aliases: &["cm2", "sqcm"],
    },
    UnitDef {
        id: "m2",
        label: "m²",
        factor: 1.0,
        aliases: &["m2", "sqm", "metvuong"],
    },
    UnitDef {
        id: "a",
        label: "Are (a)",
        factor: 100.0,
        aliases: &["a", "are"],
    },
    UnitDef {
        id: "ha",
        label: "Hectare (ha)",
        factor: 10_000.0,
        aliases: &["ha", "hecta", "hectare"],
    },
    UnitDef {
        id: "km2",
        label: "km²",
        factor: 1_000_000.0,
        aliases: &["km2", "sqkm"],
    },
    UnitDef {
        id: "in2",
        label: "in²",
        factor: 0.000_645_16,
        aliases: &["in2", "sqin"],
    },
    UnitDef {
        id: "ft2",
        label: "ft²",
        factor: 0.092_903_04,
        aliases: &["ft2", "sqft"],
    },
    UnitDef {
        id: "yd2",
        label: "yd²",
        factor: 0.836_127_36,
        aliases: &["yd2", "sqyd"],
    },
    UnitDef {
        id: "acre",
        label: "Acre (acre)",
        factor: 4_046.856_422_4,
        aliases: &["acre"],
    },
    UnitDef {
        id: "mi2",
        label: "mi²",
        factor: 2_589_988.110_336,
        aliases: &["mi2", "sqmi"],
    },
    UnitDef {
        id: "sao",
        label: "Sao (Northern VN, 360 m²)",
        factor: 360.0,
        aliases: &["sao", "saobac", "saobb"],
    },
    UnitDef {
        id: "sao_trung",
        label: "Sao (Central VN, 500 m²)",
        factor: 500.0,
        aliases: &["saotrung", "saotb"],
    },
    UnitDef {
        id: "mau",
        label: "Mau (Northern VN, 3,600 m²)",
        factor: 3600.0,
        aliases: &["mau", "maubac", "maubb"],
    },
    UnitDef {
        id: "cong",
        label: "Cong dat (Southern VN, 1,000 m²)",
        factor: 1000.0,
        aliases: &["cong", "congnam", "congdat"],
    },
    UnitDef {
        id: "cong_lon",
        label: "Cong tam lon (Southern VN, 1,296 m²)",
        factor: 1296.0,
        aliases: &["conglon"],
    },
];

const VOLUME_UNITS: &[UnitDef] = &[
    UnitDef {
        id: "ml",
        label: "Milliliter (ml)",
        factor: 0.001,
        aliases: &["ml", "cm3", "cc"],
    },
    UnitDef {
        id: "cl",
        label: "Centiliter (cl)",
        factor: 0.01,
        aliases: &["cl"],
    },
    UnitDef {
        id: "dl",
        label: "Deciliter (dl)",
        factor: 0.1,
        aliases: &["dl"],
    },
    UnitDef {
        id: "l",
        label: "Liter (l)",
        factor: 1.0,
        aliases: &["l", "lit", "liter"],
    },
    UnitDef {
        id: "m3",
        label: "Cubic meter (m³)",
        factor: 1000.0,
        aliases: &["m3", "cbm"],
    },
    UnitDef {
        id: "gal",
        label: "US gallon (gal)",
        factor: 3.785_411_784,
        aliases: &["gal", "galus", "gallon"],
    },
    UnitDef {
        id: "ukgal",
        label: "Imperial gallon (ukgal)",
        factor: 4.546_09,
        aliases: &["ukgal", "galuk"],
    },
    UnitDef {
        id: "floz",
        label: "Fluid oz (floz)",
        factor: 0.029_573_529_562_5,
        aliases: &["floz"],
    },
    UnitDef {
        id: "tsp",
        label: "Teaspoon (tsp)",
        factor: 0.004_928_921_593_75,
        aliases: &["tsp"],
    },
    UnitDef {
        id: "tbsp",
        label: "Tablespoon (tbsp)",
        factor: 0.014_786_764_781_25,
        aliases: &["tbsp"],
    },
    UnitDef {
        id: "cup",
        label: "US cup (240 ml)",
        factor: 0.236_588_236_5,
        aliases: &["cup"],
    },
    UnitDef {
        id: "pt",
        label: "US pint (pt)",
        factor: 0.473_176_473,
        aliases: &["pt", "pint"],
    },
    UnitDef {
        id: "qt",
        label: "US quart (qt)",
        factor: 0.946_352_946,
        aliases: &["qt", "quart"],
    },
    UnitDef {
        id: "bbl",
        label: "Barrel (bbl)",
        factor: 158.987_294_928,
        aliases: &["bbl", "barrel"],
    },
    UnitDef {
        id: "ft3",
        label: "ft³",
        factor: 28.316_846_592,
        aliases: &["ft3"],
    },
];

const SPEED_UNITS: &[UnitDef] = &[
    UnitDef {
        id: "mps",
        label: "m/s",
        factor: 1.0,
        aliases: &["mps", "ms", "m/s"],
    },
    UnitDef {
        id: "kmh",
        label: "km/h",
        factor: 1.0 / 3.6,
        aliases: &["kmh", "km/h", "kph"],
    },
    UnitDef {
        id: "mph",
        label: "mph",
        factor: 0.44704,
        aliases: &["mph"],
    },
    UnitDef {
        id: "knot",
        label: "Knot (nmi/h)",
        factor: 0.514_444_444,
        aliases: &["knot", "kn", "kt"],
    },
    UnitDef {
        id: "fts",
        label: "ft/s",
        factor: 0.3048,
        aliases: &["fts", "ft/s", "fps"],
    },
    UnitDef {
        id: "mach",
        label: "Mach",
        factor: 343.0,
        aliases: &["mach"],
    },
    UnitDef {
        id: "c",
        label: "Speed of light (c)",
        factor: 299_792_458.0,
        aliases: &["c"],
    },
];

const TIME_UNITS: &[UnitDef] = &[
    UnitDef {
        id: "ms",
        label: "Millisecond (ms)",
        factor: 0.001,
        aliases: &["ms", "millisecond"],
    },
    UnitDef {
        id: "s",
        label: "Second (s)",
        factor: 1.0,
        aliases: &["s", "sec", "giay", "second"],
    },
    UnitDef {
        id: "min",
        label: "Minute (min)",
        factor: 60.0,
        aliases: &["min", "phut", "minute"],
    },
    UnitDef {
        id: "h",
        label: "Hour (h)",
        factor: 3600.0,
        aliases: &["h", "hr", "gio", "hour"],
    },
    UnitDef {
        id: "d",
        label: "Day (d)",
        factor: 86_400.0,
        aliases: &["d", "day", "ngay"],
    },
    UnitDef {
        id: "w",
        label: "Week (w)",
        factor: 604_800.0,
        aliases: &["w", "wk", "week", "tuan"],
    },
    UnitDef {
        id: "mo",
        label: "Month (30d)",
        factor: 2_592_000.0,
        aliases: &["mo", "month", "thang"],
    },
    UnitDef {
        id: "y",
        label: "Year (365d)",
        factor: 31_536_000.0,
        aliases: &["y", "yr", "year", "nam"],
    },
];

const BYTES_UNITS: &[UnitDef] = &[
    UnitDef {
        id: "bit",
        label: "bit",
        factor: 0.125,
        aliases: &["bit", "bits"],
    },
    UnitDef {
        id: "b",
        label: "Byte (B)",
        factor: 1.0,
        aliases: &["b", "byte", "bytes"],
    },
    UnitDef {
        id: "kb",
        label: "KB (10³)",
        factor: 1000.0,
        aliases: &["kb"],
    },
    UnitDef {
        id: "mb",
        label: "MB (10⁶)",
        factor: 1e6,
        aliases: &["mb"],
    },
    UnitDef {
        id: "gb",
        label: "GB (10⁹)",
        factor: 1e9,
        aliases: &["gb"],
    },
    UnitDef {
        id: "tb",
        label: "TB (10¹²)",
        factor: 1e12,
        aliases: &["tb"],
    },
    UnitDef {
        id: "pb",
        label: "PB (10¹⁵)",
        factor: 1e15,
        aliases: &["pb"],
    },
    UnitDef {
        id: "kib",
        label: "KiB (2¹⁰)",
        factor: 1024.0,
        aliases: &["kib"],
    },
    UnitDef {
        id: "mib",
        label: "MiB (2²⁰)",
        factor: 1024.0 * 1024.0,
        aliases: &["mib"],
    },
    UnitDef {
        id: "gib",
        label: "GiB (2³⁰)",
        factor: 1024.0 * 1024.0 * 1024.0,
        aliases: &["gib"],
    },
    UnitDef {
        id: "tib",
        label: "TiB (2⁴⁰)",
        factor: 1024.0 * 1024.0 * 1024.0 * 1024.0,
        aliases: &["tib"],
    },
    UnitDef {
        id: "pib",
        label: "PiB (2⁵⁰)",
        factor: 1024.0 * 1024.0 * 1024.0 * 1024.0 * 1024.0,
        aliases: &["pib"],
    },
];

const PRESSURE_UNITS: &[UnitDef] = &[
    UnitDef {
        id: "pa",
        label: "Pascal (Pa)",
        factor: 1.0,
        aliases: &["pa", "pascal"],
    },
    UnitDef {
        id: "kpa",
        label: "Kilopascal (kPa)",
        factor: 1000.0,
        aliases: &["kpa"],
    },
    UnitDef {
        id: "mpa",
        label: "Megapascal (MPa)",
        factor: 1e6,
        aliases: &["mpa"],
    },
    UnitDef {
        id: "bar",
        label: "Bar",
        factor: 100_000.0,
        aliases: &["bar"],
    },
    UnitDef {
        id: "atm",
        label: "Atmosphere (atm)",
        factor: 101_325.0,
        aliases: &["atm"],
    },
    UnitDef {
        id: "psi",
        label: "PSI",
        factor: 6_894.757_293_178_3,
        aliases: &["psi"],
    },
    UnitDef {
        id: "mmhg",
        label: "mmHg (Torr)",
        factor: 133.322_387_415,
        aliases: &["mmhg", "torr"],
    },
];

const ENERGY_UNITS: &[UnitDef] = &[
    UnitDef {
        id: "j",
        label: "Joule (J)",
        factor: 1.0,
        aliases: &["j", "joule"],
    },
    UnitDef {
        id: "kj",
        label: "Kilojoule (kJ)",
        factor: 1000.0,
        aliases: &["kj"],
    },
    UnitDef {
        id: "cal",
        label: "Calorie (cal)",
        factor: 4.184,
        aliases: &["cal"],
    },
    UnitDef {
        id: "kcal",
        label: "Kilocalorie (kcal)",
        factor: 4184.0,
        aliases: &["kcal"],
    },
    UnitDef {
        id: "wh",
        label: "Watt-hour (Wh)",
        factor: 3600.0,
        aliases: &["wh"],
    },
    UnitDef {
        id: "kwh",
        label: "Kilowatt-hour (kWh)",
        factor: 3_600_000.0,
        aliases: &["kwh"],
    },
    UnitDef {
        id: "btu",
        label: "BTU",
        factor: 1_055.055_852_62,
        aliases: &["btu"],
    },
];

const POWER_UNITS: &[UnitDef] = &[
    UnitDef {
        id: "w",
        label: "Watt (W)",
        factor: 1.0,
        aliases: &["w", "watt"],
    },
    UnitDef {
        id: "kw",
        label: "Kilowatt (kW)",
        factor: 1000.0,
        aliases: &["kw"],
    },
    UnitDef {
        id: "mw",
        label: "Megawatt (MW)",
        factor: 1e6,
        aliases: &["mw"],
    },
    UnitDef {
        id: "hp",
        label: "Mechanical horsepower (HP)",
        factor: 745.699_871_582,
        aliases: &["hp", "maluc"],
    },
    UnitDef {
        id: "ps",
        label: "Metric horsepower (PS/CV)",
        factor: 735.498_75,
        aliases: &["ps", "cv"],
    },
];

const ANGLE_UNITS: &[UnitDef] = &[
    UnitDef {
        id: "deg",
        label: "Degree (°)",
        factor: 1.0,
        aliases: &["deg", "degree", "do"],
    },
    UnitDef {
        id: "rad",
        label: "Radian (rad)",
        factor: 180.0 / std::f64::consts::PI,
        aliases: &["rad", "radian"],
    },
    UnitDef {
        id: "grad",
        label: "Gradian (grad)",
        factor: 0.9,
        aliases: &["grad", "gon"],
    },
    UnitDef {
        id: "turn",
        label: "Turn (rev)",
        factor: 360.0,
        aliases: &["turn", "rev"],
    },
];

fn group_units(group: &str) -> Option<&'static [UnitDef]> {
    match group {
        "length" => Some(LENGTH_UNITS),
        "weight" => Some(WEIGHT_UNITS),
        "area" => Some(AREA_UNITS),
        "volume" => Some(VOLUME_UNITS),
        "speed" => Some(SPEED_UNITS),
        "time" => Some(TIME_UNITS),
        "bytes" => Some(BYTES_UNITS),
        "pressure" => Some(PRESSURE_UNITS),
        "energy" => Some(ENERGY_UNITS),
        "power" => Some(POWER_UNITS),
        "angle" => Some(ANGLE_UNITS),
        _ => None,
    }
}

fn find_unit<'a>(defs: &'a [UnitDef], raw: &str, field: &str) -> Result<&'a UnitDef> {
    let norm = normalize_unit(raw);
    defs.iter()
        .find(|u| u.id == norm || u.aliases.iter().any(|a| *a == norm))
        .ok_or_else(|| ToolError::field(field, format!("invalid unit `{raw}`")))
}

fn fmt_unit(v: f64) -> String {
    if v.abs() >= 1e12 || (v.abs() > 0.0 && v.abs() < 1e-6) {
        format!("{v:.6e}")
    } else {
        let s = format!("{v:.6}");
        s.trim_end_matches('0').trim_end_matches('.').to_owned()
    }
}

pub fn convert_unit(input: &Value, raw_group: &str) -> Result<ToolOutput> {
    let group = norm_group(raw_group);
    let value = num(input, &["value", "amount"], 1.0);
    let (def_from, def_to) = default_pair(group);
    let from_raw = str_field(input, &["from"]).unwrap_or(def_from);
    let to_raw = str_field(input, &["to"]).unwrap_or(def_to);

    if group == "temperature" {
        let nf = normalize_unit(from_raw);
        let nt = normalize_unit(to_raw);
        let c = match nf.as_str() {
            "c" | "celsius" | "doc" => value,
            "f" | "fahrenheit" | "dof" => (value - 32.0) * 5.0 / 9.0,
            "k" | "kelvin" => value - 273.15,
            "r" | "rankine" => (value - 491.67) * 5.0 / 9.0,
            "re" | "reaumur" => value * 1.25,
            _ => return Err(ToolError::field("from", "invalid temperature unit")),
        };
        let to_id = match nt.as_str() {
            "c" | "celsius" | "doc" => "c",
            "f" | "fahrenheit" | "dof" => "f",
            "k" | "kelvin" => "k",
            "r" | "rankine" => "r",
            "re" | "reaumur" => "re",
            _ => return Err(ToolError::field("to", "invalid temperature unit")),
        };
        let eval_temp = |id: &str| match id {
            "f" => c * 9.0 / 5.0 + 32.0,
            "k" => c + 273.15,
            "r" => (c + 273.15) * 9.0 / 5.0,
            "re" => c * 0.8,
            _ => c,
        };
        let out = eval_temp(to_id);
        let table = [
            ("c", "Celsius (°C)"),
            ("f", "Fahrenheit (°F)"),
            ("k", "Kelvin (K)"),
            ("r", "Rankine (°R)"),
            ("re", "Réaumur (°Ré)"),
        ]
        .iter()
        .map(|(id, lbl)| {
            let v = eval_temp(id);
            json!({"unit": id, "label": lbl, "value": (v * 1e6).round() / 1e6, "formatted": fmt_unit(v)})
        })
        .collect::<Vec<_>>();
        let mut res = ToolOutput::json(json!({
            "group": "temperature",
            "from": nf,
            "to": to_id,
            "value": out,
            "unit": to_raw,
            "formatted": format!("{out:.4}").trim_end_matches('0').trim_end_matches('.'),
            "below_absolute_zero": c < -273.15,
            "table": table
        }));
        if c < -273.15 {
            res = res.with_warning("Temperature is below absolute zero (-273.15 °C)");
        }
        return Ok(res);
    }

    let defs = group_units(group)
        .ok_or_else(|| ToolError::field("group", format!("invalid unit group `{raw_group}`")))?;
    let u_from = find_unit(defs, from_raw, "from")?;
    let u_to = find_unit(defs, to_raw, "to")?;
    let base_val = value * u_from.factor;
    let out = base_val / u_to.factor;
    let table: Vec<Value> = defs
        .iter()
        .map(|u| {
            let v = base_val / u.factor;
            json!({
                "unit": u.id,
                "label": u.label,
                "value": v,
                "formatted": fmt_unit(v)
            })
        })
        .collect();

    Ok(ToolOutput::json(json!({
        "group": group,
        "from": u_from.id,
        "to": u_to.id,
        "value": out,
        "unit": to_raw,
        "formatted": fmt_unit(out),
        "table": table
    })))
}
