//! Business documents (invoice, quote, receipt, PO, packing slip, expense report, ...).

use crate::calc::vn_words_amount_str;
use crate::common::*;
use omni_utility_core::{
    effective_now_utc, Artifact, ErrorCode, ExecuteOptions, Result, ToolError, ToolOutput,
};
use printpdf::path::PaintMode;
use printpdf::*;
use serde_json::{json, Value};

pub const SLUGS: &[&str] = &[
    "sales-invoice-generator",
    "quote-generator",
    "receipt-generator",
    "bill-generator",
    "proforma-invoice-generator",
    "purchase-order-generator",
    "credit-note-generator",
    "packing-slip-generator",
    "expense-report-generator",
    "hourly-invoice-generator",
];

#[derive(Clone, Copy)]
struct DocSchema {
    kind: &'static str,
    title: &'static str,
    subtitle: &'static str,
    from_label: &'static str,
    to_label: &'static str,
    number_label: &'static str,
    date_label: &'static str,
    due_label: &'static str,
    ref_label: &'static str,
    method_label: &'static str,
    shipping_label: &'static str,
    paid_label: &'static str,
    balance_label: &'static str,
    total_label: &'static str,
    default_unit: &'static str,
    show_ship_to: bool,
    show_prices: bool,
    show_discount: bool,
    show_tax: bool,
    show_shipping: bool,
    show_paid: bool,
    show_cash_change: bool,
    show_advance_refund: bool,
    show_sku: bool,
    show_date_col: bool,
    show_category_col: bool,
    show_packing_cols: bool,
    show_stamp: bool,
    show_hours_total: bool,
    signatures: &'static [&'static str],
    footer_note: &'static str,
}

fn schema_for(slug: &str, input: &Value) -> DocSchema {
    let circular_200 = str_field(input, &["circular"]).is_some_and(|s| s.contains("200"))
        || str_field(input, &["voucher_type"])
            .is_some_and(|s| s == "receipt-voucher" || s == "payment-voucher");
    let voucher_type = str_field(input, &["voucher_type"]).unwrap_or("");

    match slug {
        "quote-generator" => DocSchema {
            kind: "quote",
            title: "BÁO GIÁ",
            subtitle: "BẢNG CHÀO GIÁ SẢN PHẨM & DỊCH VỤ",
            from_label: "Đơn vị báo giá",
            to_label: "Khách hàng",
            number_label: "Số báo giá",
            date_label: "Ngày báo giá",
            due_label: "Hiệu lực đến",
            ref_label: "Dự án / Yêu cầu",
            method_label: "Điều kiện giao nhận",
            shipping_label: "Phí giao hàng / lắp đặt",
            paid_label: "Đặt cọc dự kiến",
            balance_label: "Còn lại",
            total_label: "TỔNG GIÁ TRỊ BÁO GIÁ",
            default_unit: "cái",
            show_ship_to: false,
            show_prices: true,
            show_discount: true,
            show_tax: true,
            show_shipping: true,
            show_paid: false,
            show_cash_change: false,
            show_advance_refund: false,
            show_sku: false,
            show_date_col: false,
            show_category_col: false,
            show_packing_cols: false,
            show_stamp: false,
            show_hours_total: false,
            signatures: &["Đại diện báo giá", "Xác nhận của khách hàng"],
            footer_note: "",
        },
        "receipt-generator" => {
            let is_payment_voucher = voucher_type == "payment-voucher";
            DocSchema {
                kind: if is_payment_voucher {
                    "payment-voucher"
                } else {
                    "receipt"
                },
                title: if is_payment_voucher {
                    "PHIẾU CHI"
                } else if circular_200 {
                    "PHIẾU THU"
                } else {
                    "BIÊN LAI THU TIỀN"
                },
                subtitle: if circular_200 {
                    "Ban hành theo Thông tư 200/2014/TT-BTC"
                } else {
                    "XÁC NHẬN ĐÃ THANH TOÁN"
                },
                from_label: if is_payment_voucher {
                    "Đơn vị chi tiền"
                } else {
                    "Đơn vị thu tiền"
                },
                to_label: if is_payment_voucher {
                    "Người nhận tiền"
                } else {
                    "Người nộp tiền"
                },
                number_label: "Số chứng từ",
                date_label: if is_payment_voucher {
                    "Ngày chi"
                } else {
                    "Ngày thu"
                },
                due_label: "Kỳ thanh toán",
                ref_label: "Hóa đơn / ĐH liên quan",
                method_label: "Hình thức thanh toán",
                shipping_label: "Phí khác",
                paid_label: "Số tiền đã thu",
                balance_label: "Còn lại",
                total_label: if is_payment_voucher {
                    "TỔNG SỐ TIỀN CHI"
                } else {
                    "TỔNG SỐ TIỀN ĐÃ THU"
                },
                default_unit: "lần",
                show_ship_to: false,
                show_prices: true,
                show_discount: false,
                show_tax: false,
                show_shipping: false,
                show_paid: false,
                show_cash_change: false,
                show_advance_refund: false,
                show_sku: false,
                show_date_col: false,
                show_category_col: false,
                show_packing_cols: false,
                show_stamp: true,
                show_hours_total: false,
                signatures: if circular_200 {
                    &[
                        "Thủ trưởng đơn vị",
                        "Kế toán trưởng",
                        "Người lập phiếu",
                        "Người nộp / nhận",
                        "Thủ quỹ",
                    ]
                } else {
                    &["Người nộp tiền", "Người thu tiền / Thủ quỹ"]
                },
                footer_note: "",
            }
        }
        "bill-generator" => DocSchema {
            kind: "bill",
            title: "PHIẾU TÍNH TIỀN",
            subtitle: "HÓA ĐƠN BÁN LẺ / DỊCH VỤ",
            from_label: "Cửa hàng / Quán",
            to_label: "Khách hàng",
            number_label: "Số phiếu",
            date_label: "Ngày giờ",
            due_label: "Giờ ra",
            ref_label: "Bàn / Quầy",
            method_label: "Thanh toán",
            shipping_label: "Phí phục vụ",
            paid_label: "Khách đưa",
            balance_label: "Tiền thừa trả khách",
            total_label: "TỔNG THANH TOÁN",
            default_unit: "phần",
            show_ship_to: false,
            show_prices: true,
            show_discount: true,
            show_tax: true,
            show_shipping: true,
            show_paid: false,
            show_cash_change: true,
            show_advance_refund: false,
            show_sku: false,
            show_date_col: false,
            show_category_col: false,
            show_packing_cols: false,
            show_stamp: false,
            show_hours_total: false,
            signatures: &["Thu ngân", "Khách hàng"],
            footer_note: "Cảm ơn quý khách và hẹn gặp lại!",
        },
        "proforma-invoice-generator" => DocSchema {
            kind: "proforma",
            title: "HÓA ĐƠN CHIẾU LỆ",
            subtitle: "PROFORMA INVOICE — Chứng từ tạm tính, không có giá trị kê khai thuế",
            from_label: "Bên bán (Seller / Exporter)",
            to_label: "Bên mua (Buyer / Importer)",
            number_label: "Số Proforma",
            date_label: "Ngày phát hành",
            due_label: "Hiệu lực đến",
            ref_label: "Báo giá / Hợp đồng",
            method_label: "Điều kiện / Phương thức",
            shipping_label: "Cước vận chuyển",
            paid_label: "Đặt cọc yêu cầu",
            balance_label: "Còn lại khi giao hàng",
            total_label: "TỔNG GIÁ TRỊ LÔ HÀNG",
            default_unit: "chiếc",
            show_ship_to: true,
            show_prices: true,
            show_discount: true,
            show_tax: true,
            show_shipping: true,
            show_paid: true,
            show_cash_change: false,
            show_advance_refund: false,
            show_sku: true,
            show_date_col: false,
            show_category_col: false,
            show_packing_cols: false,
            show_stamp: false,
            show_hours_total: false,
            signatures: &["Đại diện Bên bán", "Xác nhận của Bên mua"],
            footer_note: "",
        },
        "purchase-order-generator" => DocSchema {
            kind: "purchase-order",
            title: "ĐƠN ĐẶT HÀNG (PO)",
            subtitle: "PURCHASE ORDER",
            from_label: "Bên đặt hàng (Buyer)",
            to_label: "Nhà cung cấp (Supplier)",
            number_label: "Số PO",
            date_label: "Ngày đặt hàng",
            due_label: "Ngày giao dự kiến",
            ref_label: "Tham chiếu báo giá",
            method_label: "Đơn vị vận chuyển",
            shipping_label: "Phí vận chuyển",
            paid_label: "Tạm ứng PO",
            balance_label: "Còn lại khi nghiệm thu",
            total_label: "TỔNG GIÁ TRỊ ĐƠN HÀNG",
            default_unit: "cái",
            show_ship_to: true,
            show_prices: true,
            show_discount: true,
            show_tax: true,
            show_shipping: true,
            show_paid: true,
            show_cash_change: false,
            show_advance_refund: false,
            show_sku: true,
            show_date_col: false,
            show_category_col: false,
            show_packing_cols: false,
            show_stamp: false,
            show_hours_total: false,
            signatures: &["Bên đặt hàng (Buyer)", "Xác nhận Nhà cung cấp (Supplier)"],
            footer_note: "",
        },
        "credit-note-generator" => DocSchema {
            kind: "credit-note",
            title: "GIẤY GHI CÓ",
            subtitle: "CREDIT NOTE — Điều chỉnh giảm công nợ / hoàn trả",
            from_label: "Đơn vị phát hành",
            to_label: "Khách hàng",
            number_label: "Số Credit Note",
            date_label: "Ngày lập",
            due_label: "Ngày áp dụng",
            ref_label: "Số hóa đơn gốc",
            method_label: "Hình thức bù trừ",
            shipping_label: "Phí hoàn trả",
            paid_label: "Đã hoàn",
            balance_label: "Còn ghi có",
            total_label: "TỔNG GIÁ TRỊ GHI CÓ",
            default_unit: "cái",
            show_ship_to: false,
            show_prices: true,
            show_discount: false,
            show_tax: true,
            show_shipping: false,
            show_paid: false,
            show_cash_change: false,
            show_advance_refund: false,
            show_sku: false,
            show_date_col: false,
            show_category_col: false,
            show_packing_cols: false,
            show_stamp: false,
            show_hours_total: false,
            signatures: &["Đơn vị phát hành", "Khách hàng xác nhận"],
            footer_note: "",
        },
        "packing-slip-generator" => DocSchema {
            kind: "packing-slip",
            title: "PHIẾU ĐÓNG GÓI",
            subtitle: "PACKING SLIP — Chứng từ kiểm đếm hàng hóa (không hiển thị giá)",
            from_label: "Người gửi (Sender)",
            to_label: "Người nhận (Recipient)",
            number_label: "Số phiếu đóng gói",
            date_label: "Ngày đóng gói",
            due_label: "Ngày giao dự kiến",
            ref_label: "Đơn hàng gốc",
            method_label: "Đơn vị vận chuyển / Mã vận đơn",
            shipping_label: "",
            paid_label: "",
            balance_label: "",
            total_label: "",
            default_unit: "cái",
            show_ship_to: true,
            show_prices: false,
            show_discount: false,
            show_tax: false,
            show_shipping: false,
            show_paid: false,
            show_cash_change: false,
            show_advance_refund: false,
            show_sku: true,
            show_date_col: false,
            show_category_col: false,
            show_packing_cols: true,
            show_stamp: false,
            show_hours_total: false,
            signatures: &["Người đóng gói", "Đơn vị vận chuyển", "Người nhận kiểm đếm"],
            footer_note: "",
        },
        "expense-report-generator" => DocSchema {
            kind: "expense-report",
            title: "BÁO CÁO CHI PHÍ",
            subtitle: "BẢNG KÊ ĐỀ NGHỊ THANH TOÁN / HOÀN ỨNG",
            from_label: "Người đề nghị (Claimant)",
            to_label: "Đơn vị / Bộ phận phê duyệt",
            number_label: "Số báo cáo",
            date_label: "Ngày lập",
            due_label: "Kỳ công tác",
            ref_label: "Đợt / Dự án",
            method_label: "Hình thức thanh toán",
            shipping_label: "",
            paid_label: "Đã tạm ứng",
            balance_label: "Đề nghị thanh toán thêm",
            total_label: "TỔNG CHI PHÍ ĐÃ KÊ",
            default_unit: "lần",
            show_ship_to: false,
            show_prices: true,
            show_discount: false,
            show_tax: false,
            show_shipping: false,
            show_paid: false,
            show_cash_change: false,
            show_advance_refund: true,
            show_sku: false,
            show_date_col: true,
            show_category_col: true,
            show_packing_cols: false,
            show_stamp: false,
            show_hours_total: false,
            signatures: if circular_200 {
                &[
                    "Người đề nghị (Creator)",
                    "Kế toán kiểm tra (Checker)",
                    "Thủ trưởng phê duyệt (Approver)",
                    "Thủ quỹ",
                ]
            } else {
                &[
                    "Người đề nghị (Creator)",
                    "Kế toán kiểm tra (Checker)",
                    "Người phê duyệt (Approver)",
                ]
            },
            footer_note: "",
        },
        "hourly-invoice-generator" => DocSchema {
            kind: "invoice-hours",
            title: "HÓA ĐƠN DỊCH VỤ THEO GIỜ",
            subtitle: "TIMESHEET & HOURLY BILLING STATEMENT",
            from_label: "Người cung cấp dịch vụ",
            to_label: "Khách hàng",
            number_label: "Số hóa đơn",
            date_label: "Ngày lập",
            due_label: "Hạn thanh toán",
            ref_label: "Dự án / Hợp đồng",
            method_label: "Hình thức thanh toán",
            shipping_label: "Phí khác",
            paid_label: "Đã tạm ứng",
            balance_label: "Còn phải thanh toán",
            total_label: "TỔNG CỘNG THANH TOÁN",
            default_unit: "giờ",
            show_ship_to: false,
            show_prices: true,
            show_discount: true,
            show_tax: true,
            show_shipping: true,
            show_paid: true,
            show_cash_change: false,
            show_advance_refund: false,
            show_sku: false,
            show_date_col: true,
            show_category_col: false,
            show_packing_cols: false,
            show_stamp: false,
            show_hours_total: true,
            signatures: &["Người cung cấp dịch vụ", "Khách hàng xác nhận"],
            footer_note: "",
        },
        _ => DocSchema {
            kind: "invoice",
            title: "HÓA ĐƠN BÁN HÀNG",
            subtitle: "SALES INVOICE",
            from_label: "Bên bán (Seller)",
            to_label: "Khách hàng (Buyer)",
            number_label: "Số hóa đơn",
            date_label: "Ngày lập",
            due_label: "Hạn thanh toán",
            ref_label: "Tham chiếu",
            method_label: "Hình thức thanh toán",
            shipping_label: "Phí vận chuyển",
            paid_label: "Đã thanh toán",
            balance_label: "Còn phải trả",
            total_label: "TỔNG CỘNG",
            default_unit: "cái",
            show_ship_to: true,
            show_prices: true,
            show_discount: true,
            show_tax: true,
            show_shipping: true,
            show_paid: true,
            show_cash_change: false,
            show_advance_refund: false,
            show_sku: false,
            show_date_col: false,
            show_category_col: false,
            show_packing_cols: false,
            show_stamp: false,
            show_hours_total: false,
            signatures: &["Người lập / Bên bán", "Khách hàng"],
            footer_note: "",
        },
    }
}

fn is_zero_decimal_currency(currency: &str) -> bool {
    matches!(
        currency.trim().to_ascii_uppercase().as_str(),
        "" | "VND" | "JPY" | "KRW"
    )
}

fn round_currency(v: f64, currency: &str) -> f64 {
    if is_zero_decimal_currency(currency) {
        v.round()
    } else {
        (v * 100.0).round() / 100.0
    }
}

fn format_en_grouped(abs_val: f64, decimals: usize) -> String {
    let fixed = format!("{abs_val:.decimals$}");
    let (int_part, dec_part) = fixed.split_once('.').unwrap_or((&fixed, ""));
    let mut grouped = String::with_capacity(int_part.len() + int_part.len() / 3);
    for (i, c) in int_part.chars().enumerate() {
        if i > 0 && (int_part.len() - i).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(c);
    }
    if decimals > 0 {
        format!("{grouped}.{dec_part}")
    } else {
        grouped
    }
}

fn money(v: f64, currency: &str) -> String {
    let neg = v < -0.000_001;
    let abs = v.abs();
    let sign = if neg { "-" } else { "" };
    match currency.trim().to_ascii_uppercase().as_str() {
        "" | "VND" => format!("{sign}{} ₫", vn_int(abs.round() as i64)),
        "USD" => format!("{sign}${}", format_en_grouped(abs, 2)),
        "EUR" => format!("{sign}€{}", format_en_grouped(abs, 2)),
        "GBP" => format!("{sign}£{}", format_en_grouped(abs, 2)),
        "JPY" => format!("{sign}¥{}", vn_int(abs.round() as i64)),
        other => format!("{sign}{} {other}", format_en_grouped(abs, 2)),
    }
}

fn fmt_num(v: f64) -> String {
    if (v - v.round()).abs() < 1e-6 {
        format!("{}", v.round() as i64)
    } else {
        format!("{v:.2}")
            .trim_end_matches('0')
            .trim_end_matches('.')
            .to_owned()
    }
}

#[derive(Clone)]
struct LineItem {
    sku: String,
    date: String,
    category: String,
    name: String,
    qty: f64,
    ordered_qty: f64,
    shipped_qty: f64,
    weight_kg: f64,
    price: f64,
    unit: String,
}

fn parse_item_f64(item: &Value, keys: &[&str], default: f64) -> f64 {
    for k in keys {
        if let Some(v) = item.get(*k) {
            if let Some(f) = v.as_f64() {
                return f;
            }
            if let Some(s) = v.as_str() {
                let t = s.trim();
                if let Ok(f) = t.parse::<f64>() {
                    return f;
                }
                if let Ok(f) = t.replace('.', "").replace(',', ".").parse::<f64>() {
                    return f;
                }
            }
        }
    }
    default
}

fn parse_items(input: &Value, schema: &DocSchema) -> Vec<LineItem> {
    let arr = input
        .get("items")
        .or_else(|| input.get("expenses"))
        .or_else(|| input.get("lines"))
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut out = Vec::new();
    for item in arr {
        let name = item
            .get("name")
            .or_else(|| item.get("description"))
            .or_else(|| item.get("content"))
            .and_then(Value::as_str)
            .unwrap_or("Hạng mục")
            .to_owned();
        let sku = item
            .get("sku")
            .or_else(|| item.get("code"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned();
        let date = item
            .get("date")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned();
        let category = item
            .get("category")
            .or_else(|| item.get("type"))
            .and_then(Value::as_str)
            .unwrap_or("Chi phí chung")
            .to_owned();
        let qty = parse_item_f64(&item, &["qty", "quantity", "hours"], 1.0);
        let ordered_qty =
            parse_item_f64(&item, &["ordered_qty", "ordered", "qty", "quantity"], qty);
        let shipped_qty = parse_item_f64(
            &item,
            &["shipped_qty", "delivered_qty", "shipped", "qty", "quantity"],
            ordered_qty,
        );
        let weight_kg = parse_item_f64(&item, &["weight_kg", "weight"], 0.0);
        let price = parse_item_f64(&item, &["price", "rate", "amount"], 0.0);
        let unit = item
            .get("unit")
            .and_then(Value::as_str)
            .unwrap_or(schema.default_unit)
            .to_owned();
        out.push(LineItem {
            sku,
            date,
            category,
            name,
            qty,
            ordered_qty,
            shipped_qty,
            weight_kg,
            price,
            unit,
        });
    }
    if out.is_empty() {
        out.push(LineItem {
            sku: "".to_owned(),
            date: "".to_owned(),
            category: "Chi phí chung".to_owned(),
            name: if schema.kind == "expense-report" {
                "Khoản chi".to_owned()
            } else if schema.kind == "packing-slip" {
                "Kiện hàng tiêu chuẩn".to_owned()
            } else {
                "Dịch vụ".to_owned()
            },
            qty: 1.0,
            ordered_qty: 1.0,
            shipped_qty: 1.0,
            weight_kg: parse_item_f64(input, &["total_weight", "weight"], 0.0),
            price: parse_item_f64(input, &["amount"], 0.0),
            unit: schema.default_unit.to_owned(),
        });
    }
    out
}

#[derive(Clone)]
struct DocContext {
    schema: DocSchema,
    title: String,
    number: String,
    date: String,
    due_date: String,
    ref_no: String,
    method: String,
    tracking: String,
    reason: String,
    attached_docs: String,
    currency: String,
    accent_hex: String,
    accent_rgb: (f32, f32, f32),
    from_name: String,
    from_addr: String,
    from_phone: String,
    from_email: String,
    from_tax_id: String,
    from_dept: String,
    to_name: String,
    to_addr: String,
    to_phone: String,
    to_email: String,
    to_tax_id: String,
    ship_to: String,
    box_info: String,
    dimensions: String,
    total_weight_kg: f64,
    items: Vec<LineItem>,
    subtotal: f64,
    discount_val: f64,
    discount_is_amt: bool,
    discount_amount: f64,
    tax_rate: f64,
    tax: f64,
    shipping: f64,
    total: f64,
    paid: f64,
    cash_given: f64,
    change_due: f64,
    balance: f64,
    refund_due: f64,
    total_hours: f64,
    total_ordered: f64,
    total_shipped: f64,
    amount_in_words: String,
    bank_info: String,
    terms: String,
    notes: String,
    signature_text: String,
    logo_bytes: Option<EmbeddedImage>,
    sig_bytes: Option<EmbeddedImage>,
}

type EmbeddedImage = (Vec<u8>, &'static str, u32, u32, Vec<u8>);

fn parse_accent(input: &Value) -> (String, (f32, f32, f32)) {
    let raw = str_field(input, &["accent_color", "accent", "color"])
        .unwrap_or("#0f766e")
        .trim();
    let hex = raw.strip_prefix('#').unwrap_or(raw);
    let parsed = if hex.len() == 6 {
        let r = u8::from_str_radix(&hex[0..2], 16);
        let g = u8::from_str_radix(&hex[2..4], 16);
        let b = u8::from_str_radix(&hex[4..6], 16);
        match (r, g, b) {
            (Ok(r), Ok(g), Ok(b)) => Some((r, g, b)),
            _ => None,
        }
    } else if hex.len() == 3 {
        let r = u8::from_str_radix(&hex[0..1].repeat(2), 16);
        let g = u8::from_str_radix(&hex[1..2].repeat(2), 16);
        let b = u8::from_str_radix(&hex[2..3].repeat(2), 16);
        match (r, g, b) {
            (Ok(r), Ok(g), Ok(b)) => Some((r, g, b)),
            _ => None,
        }
    } else {
        None
    };
    let (r, g, b) = parsed.unwrap_or((15, 118, 110));
    (
        format!("#{r:02x}{g:02x}{b:02x}"),
        (
            f32::from(r) / 255.0,
            f32::from(g) / 255.0,
            f32::from(b) / 255.0,
        ),
    )
}

fn decode_embedded_image(input: &Value, keys: &[&str]) -> Option<EmbeddedImage> {
    let raw = str_field(input, keys)?.trim();
    if raw.is_empty() {
        return None;
    }
    let bytes = decode_base64(raw).ok()?;
    let dyn_img = ::image::load_from_memory(&bytes).ok()?;
    let rgba = dyn_img.to_rgba8();
    let (w, h) = rgba.dimensions();
    if w == 0 || h == 0 || w > 4096 || h > 4096 {
        return None;
    }
    // Composite RGBA over white for clean PDF ImageXObject (RGB8) and safe re-encoded PNG for HTML.
    let mut rgb = Vec::with_capacity((w * h * 3) as usize);
    for p in rgba.pixels() {
        let a = f32::from(p[3]) / 255.0;
        let inv = 1.0 - a;
        let r = (f32::from(p[0]) * a + 255.0 * inv).round() as u8;
        let g = (f32::from(p[1]) * a + 255.0 * inv).round() as u8;
        let b = (f32::from(p[2]) * a + 255.0 * inv).round() as u8;
        rgb.push(r);
        rgb.push(g);
        rgb.push(b);
    }
    let mut png_bytes = Vec::new();
    ::image::DynamicImage::ImageRgba8(rgba)
        .write_to(
            &mut std::io::Cursor::new(&mut png_bytes),
            ::image::ImageFormat::Png,
        )
        .ok()?;
    Some((png_bytes, "image/png", w, h, rgb))
}

fn build_context(slug: &str, input: &Value, default_date: &str) -> DocContext {
    let schema = schema_for(slug, input);
    let title = str_field(input, &["title"])
        .unwrap_or(schema.title)
        .to_owned();
    let number = str_field(input, &["number", "invoice_no", "po_number", "doc_no"])
        .unwrap_or("0001")
        .to_owned();
    let date = str_field(input, &["date"])
        .unwrap_or(default_date)
        .to_owned();
    let due_date = str_field(
        input,
        &["due_date", "valid_until", "delivery_date", "period"],
    )
    .unwrap_or("")
    .to_owned();
    let ref_no = str_field(
        input,
        &[
            "ref_no",
            "reference",
            "original_invoice",
            "table",
            "counter",
            "project",
        ],
    )
    .unwrap_or("")
    .to_owned();
    let method = str_field(input, &["method", "payment_method", "carrier"])
        .unwrap_or(if schema.kind == "receipt" {
            "Tiền mặt / Chuyển khoản"
        } else {
            ""
        })
        .to_owned();
    let tracking = str_field(input, &["tracking", "tracking_no", "waybill"])
        .unwrap_or("")
        .to_owned();
    let reason = str_field(input, &["reason", "ly_do", "purpose"])
        .unwrap_or("")
        .to_owned();
    let attached_docs = str_field(input, &["attached_docs", "kem_theo", "attachments"])
        .unwrap_or("")
        .to_owned();
    let currency = str_field(input, &["currency"])
        .unwrap_or("VND")
        .trim()
        .to_ascii_uppercase();
    let (accent_hex, accent_rgb) = parse_accent(input);

    let from_name = str_field(
        input,
        &[
            "from_name",
            "seller_name",
            "seller",
            "sender_name",
            "claimant_name",
            "buyer_company",
        ],
    )
    .unwrap_or(if schema.kind == "expense-report" {
        "Nhân viên đề nghị"
    } else if schema.kind == "purchase-order" {
        "Công ty đặt hàng"
    } else {
        "Công ty của bạn"
    })
    .to_owned();
    let from_addr = str_field(
        input,
        &[
            "from_address",
            "seller_address",
            "address",
            "sender_address",
        ],
    )
    .unwrap_or("")
    .to_owned();
    let from_phone = str_field(
        input,
        &["from_phone", "seller_phone", "phone", "sender_phone"],
    )
    .unwrap_or("")
    .to_owned();
    let from_email = str_field(input, &["from_email", "seller_email", "email"])
        .unwrap_or("")
        .to_owned();
    let from_tax_id = str_field(input, &["from_tax_id", "seller_tax_id", "tax_id"])
        .unwrap_or("")
        .to_owned();
    let from_dept = str_field(input, &["department"]).unwrap_or("").to_owned();

    let to_name = str_field(
        input,
        &[
            "to_name",
            "buyer_name",
            "customer",
            "supplier_name",
            "recipient_name",
            "approver_name",
        ],
    )
    .unwrap_or(if schema.kind == "purchase-order" {
        "Nhà cung cấp"
    } else if schema.kind == "expense-report" {
        "Phòng Kế toán / Ban Giám đốc"
    } else {
        "Khách hàng"
    })
    .to_owned();
    let to_addr = str_field(
        input,
        &[
            "to_address",
            "buyer_address",
            "supplier_address",
            "recipient_address",
        ],
    )
    .unwrap_or("")
    .to_owned();
    let to_phone = str_field(
        input,
        &[
            "to_phone",
            "buyer_phone",
            "supplier_phone",
            "recipient_phone",
        ],
    )
    .unwrap_or("")
    .to_owned();
    let to_email = str_field(input, &["to_email", "buyer_email", "supplier_email"])
        .unwrap_or("")
        .to_owned();
    let to_tax_id = str_field(input, &["to_tax_id", "buyer_tax_id", "customer_tax_id"])
        .unwrap_or("")
        .to_owned();

    let ship_to = str_field(input, &["ship_to", "delivery_address", "warehouse_address"])
        .unwrap_or("")
        .to_owned();
    let box_info = str_field(input, &["box_number", "box_no", "boxes", "package_count"])
        .unwrap_or("")
        .to_owned();
    let dimensions = str_field(input, &["dimensions", "size_cm"])
        .unwrap_or("")
        .to_owned();

    let items = parse_items(input, &schema);
    let total_hours: f64 = items.iter().map(|i| i.qty).sum();
    let total_ordered: f64 = items.iter().map(|i| i.ordered_qty).sum();
    let total_shipped: f64 = items.iter().map(|i| i.shipped_qty).sum();
    let items_weight: f64 = items.iter().map(|i| i.weight_kg * i.shipped_qty).sum();
    let total_weight_kg = parse_item_f64(input, &["total_weight", "weight"], items_weight);

    let subtotal: f64 = if schema.show_prices {
        items.iter().map(|i| i.qty * i.price).sum()
    } else {
        0.0
    };
    let discount_val = if schema.show_discount {
        parse_item_f64(input, &["discount"], 0.0).max(0.0)
    } else {
        0.0
    };
    let discount_is_amt = str_field(input, &["discount_type"]).is_some_and(|t| {
        matches!(
            t.trim().to_ascii_lowercase().as_str(),
            "amt" | "amount" | "fixed"
        )
    });
    let discount_amount = if !schema.show_discount {
        0.0
    } else if discount_is_amt {
        discount_val.min(subtotal)
    } else {
        subtotal * discount_val / 100.0
    };
    let tax_rate = if schema.show_tax {
        parse_item_f64(input, &["tax_rate", "vat"], 0.0).max(0.0)
    } else {
        0.0
    };
    let tax = if schema.show_tax {
        (subtotal - discount_amount) * tax_rate / 100.0
    } else {
        0.0
    };
    let shipping = if schema.show_shipping {
        parse_item_f64(input, &["shipping", "service_fee"], 0.0).max(0.0)
    } else {
        0.0
    };
    let total = if schema.show_prices {
        subtotal - discount_amount + tax + shipping
    } else {
        0.0
    };

    let paid = parse_item_f64(input, &["paid", "deposit", "advance"], 0.0).max(0.0);
    let cash_given = parse_item_f64(input, &["cash_given", "tendered", "paid"], 0.0).max(0.0);
    let change_due = if schema.show_cash_change && cash_given > 0.0 {
        (cash_given - total).max(0.0)
    } else {
        0.0
    };

    let (balance, refund_due) = if schema.show_advance_refund {
        if total >= paid {
            (total - paid, 0.0)
        } else {
            (0.0, paid - total)
        }
    } else if schema.show_paid {
        ((total - paid).max(0.0), 0.0)
    } else {
        (0.0, 0.0)
    };

    let words_val = if schema.show_advance_refund {
        (total - paid).abs()
    } else {
        total
    };
    let amount_in_words = if schema.show_prices {
        vn_words_amount_str(words_val, &currency, true)
    } else {
        String::new()
    };

    let bank_info = str_field(input, &["bank_info", "payment_info"])
        .unwrap_or("")
        .to_owned();
    let terms = str_field(input, &["terms", "payment_terms"])
        .unwrap_or("")
        .to_owned();
    let notes = str_field(input, &["notes", "note"])
        .unwrap_or("")
        .to_owned();
    let signature_text = str_field(input, &["signature_text", "signer"])
        .unwrap_or("")
        .to_owned();
    let logo_bytes = decode_embedded_image(input, &["logo_base64", "logo_data_uri", "logo"]);
    let sig_bytes = decode_embedded_image(input, &["signature_base64", "signature_image"]);

    DocContext {
        schema,
        title,
        number,
        date,
        due_date,
        ref_no,
        method,
        tracking,
        reason,
        attached_docs,
        currency,
        accent_hex,
        accent_rgb,
        from_name,
        from_addr,
        from_phone,
        from_email,
        from_tax_id,
        from_dept,
        to_name,
        to_addr,
        to_phone,
        to_email,
        to_tax_id,
        ship_to,
        box_info,
        dimensions,
        total_weight_kg,
        items,
        subtotal,
        discount_val,
        discount_is_amt,
        discount_amount,
        tax_rate,
        tax,
        shipping,
        total,
        paid,
        cash_given,
        change_due,
        balance,
        refund_due,
        total_hours,
        total_ordered,
        total_shipped,
        amount_in_words,
        bank_info,
        terms,
        notes,
        signature_text,
        logo_bytes,
        sig_bytes,
    }
}

fn build_json(ctx: &DocContext) -> Value {
    let cur = &ctx.currency;
    if !ctx.schema.show_prices {
        return json!({
            "document_type": ctx.schema.kind,
            "title": ctx.title,
            "number": ctx.number,
            "date": ctx.date,
            "prices_omitted": true,
            "items": ctx.items.len(),
            "total_ordered": round_currency(ctx.total_ordered, "USD"),
            "total_shipped": round_currency(ctx.total_shipped, "USD"),
            "total_weight_kg": round_currency(ctx.total_weight_kg, "USD"),
            "boxes": ctx.box_info,
            "tracking": ctx.tracking
        });
    }
    let mut obj = json!({
        "document_type": ctx.schema.kind,
        "title": ctx.title,
        "number": ctx.number,
        "date": ctx.date,
        "currency": cur,
        "items": ctx.items.len(),
        "subtotal": round_currency(ctx.subtotal, cur),
        "discount": round_currency(ctx.discount_amount, cur),
        "tax": round_currency(ctx.tax, cur),
        "shipping": round_currency(ctx.shipping, cur),
        "total": round_currency(ctx.total, cur),
        "amount_in_words": ctx.amount_in_words,
        "formatted": {
            "subtotal": money(ctx.subtotal, cur),
            "discount": money(ctx.discount_amount, cur),
            "tax": money(ctx.tax, cur),
            "shipping": money(ctx.shipping, cur),
            "total": money(ctx.total, cur)
        }
    });
    if ctx.schema.show_paid {
        obj["paid"] = json!(round_currency(ctx.paid, cur));
        obj["balance"] = json!(round_currency(ctx.balance, cur));
        obj["formatted"]["paid"] = json!(money(ctx.paid, cur));
        obj["formatted"]["balance"] = json!(money(ctx.balance, cur));
    }
    if ctx.schema.show_cash_change {
        obj["cash_given"] = json!(round_currency(ctx.cash_given, cur));
        obj["change"] = json!(round_currency(ctx.change_due, cur));
        obj["formatted"]["cash_given"] = json!(money(ctx.cash_given, cur));
        obj["formatted"]["change"] = json!(money(ctx.change_due, cur));
    }
    if ctx.schema.show_advance_refund {
        obj["advance"] = json!(round_currency(ctx.paid, cur));
        obj["net_payable"] = json!(round_currency(ctx.balance, cur));
        obj["refund_due"] = json!(round_currency(ctx.refund_due, cur));
        obj["status"] = json!(if ctx.refund_due > 0.0 {
            "refund_company"
        } else {
            "reimburse"
        });
        obj["formatted"]["advance"] = json!(money(ctx.paid, cur));
        obj["formatted"]["net_payable"] = json!(money(ctx.balance, cur));
        obj["formatted"]["refund_due"] = json!(money(ctx.refund_due, cur));
    }
    if ctx.schema.show_hours_total {
        obj["total_hours"] = json!((ctx.total_hours * 100.0).round() / 100.0);
    }
    obj
}

fn build_html(ctx: &DocContext) -> String {
    let s = &ctx.schema;
    let cur = &ctx.currency;
    let accent = &ctx.accent_hex;

    let logo_html = if let Some((png, mime, _, _, _)) = &ctx.logo_bytes {
        format!(
            r#"<img src="data:{mime};base64,{}" alt="Logo" style="max-height:56px;max-width:160px;object-fit:contain;margin-bottom:8px"><br>"#,
            b64(png)
        )
    } else {
        String::new()
    };

    let stamp_html = if s.show_stamp {
        r#"<div class="stamp">ĐÃ THANH TOÁN</div>"#.to_owned()
    } else {
        String::new()
    };

    let mut meta_lines = vec![
        format!(
            "{}: <strong>{}</strong>",
            html_escape(s.number_label),
            html_escape(&ctx.number)
        ),
        format!("{}: {}", html_escape(s.date_label), html_escape(&ctx.date)),
    ];
    if !ctx.due_date.is_empty() {
        meta_lines.push(format!(
            "{}: {}",
            html_escape(s.due_label),
            html_escape(&ctx.due_date)
        ));
    }
    if !ctx.ref_no.is_empty() {
        meta_lines.push(format!(
            "{}: {}",
            html_escape(s.ref_label),
            html_escape(&ctx.ref_no)
        ));
    }
    if !ctx.method.is_empty() {
        meta_lines.push(format!(
            "{}: {}",
            html_escape(s.method_label),
            html_escape(&ctx.method)
        ));
    }
    if !ctx.tracking.is_empty() {
        meta_lines.push(format!("Mã vận đơn: {}", html_escape(&ctx.tracking)));
    }
    if !ctx.box_info.is_empty() {
        meta_lines.push(format!("Số kiện: {}", html_escape(&ctx.box_info)));
    }
    if !ctx.dimensions.is_empty() {
        meta_lines.push(format!("Kích thước: {}", html_escape(&ctx.dimensions)));
    }
    if !ctx.reason.is_empty() {
        meta_lines.push(format!("Lý do: {}", html_escape(&ctx.reason)));
    }
    if !ctx.attached_docs.is_empty() {
        meta_lines.push(format!("Kèm theo: {}", html_escape(&ctx.attached_docs)));
    }

    let party_block = |label: &str,
                       name: &str,
                       addr: &str,
                       phone: &str,
                       email: &str,
                       tax_id: &str,
                       dept: &str| {
        let mut lines = vec![format!(
            r#"<div class="label">{}</div><div class="party-name">{}</div>"#,
            html_escape(label),
            html_escape(name)
        )];
        if !dept.is_empty() {
            lines.push(format!("<div>Phòng ban: {}</div>", html_escape(dept)));
        }
        if !tax_id.is_empty() {
            lines.push(format!("<div>MST: {}</div>", html_escape(tax_id)));
        }
        if !addr.is_empty() {
            lines.push(format!("<div>Địa chỉ: {}</div>", html_escape(addr)));
        }
        if !phone.is_empty() {
            lines.push(format!("<div>SĐT: {}</div>", html_escape(phone)));
        }
        if !email.is_empty() {
            lines.push(format!("<div>Email: {}</div>", html_escape(email)));
        }
        format!(r#"<div class="card">{}</div>"#, lines.join(""))
    };

    let from_card = party_block(
        s.from_label,
        &ctx.from_name,
        &ctx.from_addr,
        &ctx.from_phone,
        &ctx.from_email,
        &ctx.from_tax_id,
        &ctx.from_dept,
    );
    let to_card = party_block(
        s.to_label,
        &ctx.to_name,
        &ctx.to_addr,
        &ctx.to_phone,
        &ctx.to_email,
        &ctx.to_tax_id,
        "",
    );
    let ship_card = if s.show_ship_to && !ctx.ship_to.is_empty() {
        format!(
            r#"<div class="card" style="margin-top:12px"><div class="label">Địa chỉ giao nhận (Ship To)</div><div>{}</div></div>"#,
            html_escape(&ctx.ship_to)
        )
    } else {
        String::new()
    };

    let (thead, tbody) = if s.show_packing_cols {
        let head = "<tr><th>STT</th><th>Mã hàng</th><th>Tên hàng hóa</th><th>ĐVT</th><th class=\"r\">SL đặt</th><th class=\"r\">SL giao</th><th class=\"r\">KL (kg)</th><th class=\"c\">Kiểm</th></tr>".to_owned();
        let body = ctx
            .items
            .iter()
            .enumerate()
            .map(|(idx, it)| {
                format!(
                    "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td class=\"r\">{}</td><td class=\"r\">{}</td><td class=\"r\">{}</td><td class=\"c\">☐</td></tr>",
                    idx + 1,
                    html_escape(&it.sku),
                    html_escape(&it.name),
                    html_escape(&it.unit),
                    fmt_num(it.ordered_qty),
                    fmt_num(it.shipped_qty),
                    fmt_num(it.weight_kg * it.shipped_qty)
                )
            })
            .collect::<Vec<_>>()
            .join("");
        (head, body)
    } else if s.show_category_col {
        let head = "<tr><th>STT</th><th>Ngày chi</th><th>Loại chi phí</th><th>Nội dung chi</th><th class=\"r\">Số tiền</th></tr>".to_owned();
        let body = ctx
            .items
            .iter()
            .enumerate()
            .map(|(idx, it)| {
                let d = if it.date.is_empty() {
                    &ctx.date
                } else {
                    &it.date
                };
                format!(
                    "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td class=\"r\">{}</td></tr>",
                    idx + 1,
                    html_escape(d),
                    html_escape(&it.category),
                    html_escape(&it.name),
                    money(it.qty * it.price, cur)
                )
            })
            .collect::<Vec<_>>()
            .join("");
        (head, body)
    } else if s.show_date_col {
        let head = "<tr><th>STT</th><th>Ngày làm</th><th>Nội dung công việc</th><th class=\"r\">Số giờ</th><th class=\"r\">Đơn giá/giờ</th><th class=\"r\">Thành tiền</th></tr>".to_owned();
        let body = ctx
            .items
            .iter()
            .enumerate()
            .map(|(idx, it)| {
                let d = if it.date.is_empty() { &ctx.date } else { &it.date };
                format!(
                    "<tr><td>{}</td><td>{}</td><td>{}</td><td class=\"r\">{}</td><td class=\"r\">{}</td><td class=\"r\">{}</td></tr>",
                    idx + 1,
                    html_escape(d),
                    html_escape(&it.name),
                    fmt_num(it.qty),
                    money(it.price, cur),
                    money(it.qty * it.price, cur)
                )
            })
            .collect::<Vec<_>>()
            .join("");
        (head, body)
    } else if s.show_sku {
        let head = "<tr><th>STT</th><th>Mã hàng</th><th>Mô tả hàng hóa</th><th>ĐVT</th><th class=\"r\">SL</th><th class=\"r\">Đơn giá</th><th class=\"r\">Thành tiền</th></tr>".to_owned();
        let body = ctx
            .items
            .iter()
            .enumerate()
            .map(|(idx, it)| {
                format!(
                    "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td class=\"r\">{}</td><td class=\"r\">{}</td><td class=\"r\">{}</td></tr>",
                    idx + 1,
                    html_escape(&it.sku),
                    html_escape(&it.name),
                    html_escape(&it.unit),
                    fmt_num(it.qty),
                    money(it.price, cur),
                    money(it.qty * it.price, cur)
                )
            })
            .collect::<Vec<_>>()
            .join("");
        (head, body)
    } else {
        let head = "<tr><th>STT</th><th>Hạng mục</th><th>ĐVT</th><th class=\"r\">SL</th><th class=\"r\">Đơn giá</th><th class=\"r\">Thành tiền</th></tr>".to_owned();
        let body = ctx
            .items
            .iter()
            .enumerate()
            .map(|(idx, it)| {
                format!(
                    "<tr><td>{}</td><td>{}</td><td>{}</td><td class=\"r\">{}</td><td class=\"r\">{}</td><td class=\"r\">{}</td></tr>",
                    idx + 1,
                    html_escape(&it.name),
                    html_escape(&it.unit),
                    fmt_num(it.qty),
                    money(it.price, cur),
                    money(it.qty * it.price, cur)
                )
            })
            .collect::<Vec<_>>()
            .join("");
        (head, body)
    };

    let totals_html = if !s.show_prices {
        format!(
            r#"<div class="totals">
<div><span>Tổng số mặt hàng</span><span>{}</span></div>
<div><span>Tổng SL đặt</span><span>{}</span></div>
<div><span>Tổng SL giao</span><span>{}</span></div>
<div class="total"><span>Tổng trọng lượng</span><span>{} kg</span></div>
</div>"#,
            ctx.items.len(),
            fmt_num(ctx.total_ordered),
            fmt_num(ctx.total_shipped),
            fmt_num(ctx.total_weight_kg)
        )
    } else {
        let mut t = String::from(r#"<div class="totals">"#);
        if s.show_hours_total {
            t.push_str(&format!(
                "<div><span>Tổng số giờ</span><span>{} giờ</span></div>",
                fmt_num(ctx.total_hours)
            ));
        }
        t.push_str(&format!(
            "<div><span>Tạm tính</span><span>{}</span></div>",
            money(ctx.subtotal, cur)
        ));
        if s.show_discount {
            let dlabel = if ctx.discount_is_amt {
                "Chiết khấu".to_owned()
            } else {
                format!("Chiết khấu ({}%)", fmt_num(ctx.discount_val))
            };
            t.push_str(&format!(
                "<div><span>{}</span><span>-{}</span></div>",
                html_escape(&dlabel),
                money(ctx.discount_amount, cur)
            ));
        }
        if s.show_tax {
            t.push_str(&format!(
                "<div><span>Thuế GTGT ({}%)</span><span>{}</span></div>",
                fmt_num(ctx.tax_rate),
                money(ctx.tax, cur)
            ));
        }
        if s.show_shipping && ctx.shipping > 0.0 {
            t.push_str(&format!(
                "<div><span>{}</span><span>{}</span></div>",
                html_escape(s.shipping_label),
                money(ctx.shipping, cur)
            ));
        }
        t.push_str(&format!(
            r#"<div class="total"><span>{}</span><span>{}</span></div>"#,
            html_escape(s.total_label),
            money(ctx.total, cur)
        ));
        if s.show_paid && ctx.paid > 0.0 {
            t.push_str(&format!(
                "<div><span>{}</span><span>{}</span></div>",
                html_escape(s.paid_label),
                money(ctx.paid, cur)
            ));
            t.push_str(&format!(
                "<div><span><strong>{}</strong></span><span><strong>{}</strong></span></div>",
                html_escape(s.balance_label),
                money(ctx.balance, cur)
            ));
        }
        if s.show_cash_change && ctx.cash_given > 0.0 {
            t.push_str(&format!(
                "<div><span>Khách đưa</span><span>{}</span></div><div><span><strong>Tiền thừa trả khách</strong></span><span><strong>{}</strong></span></div>",
                money(ctx.cash_given, cur),
                money(ctx.change_due, cur)
            ));
        }
        if s.show_advance_refund {
            t.push_str(&format!(
                "<div><span>Đã tạm ứng</span><span>{}</span></div>",
                money(ctx.paid, cur)
            ));
            if ctx.refund_due > 0.0 {
                t.push_str(&format!(
                    r#"<div class="total"><span>Số tiền phải hoàn lại</span><span>{}</span></div>"#,
                    money(ctx.refund_due, cur)
                ));
            } else {
                t.push_str(&format!(
                    r#"<div class="total"><span>Đề nghị thanh toán thêm</span><span>{}</span></div>"#,
                    money(ctx.balance, cur)
                ));
            }
        }
        t.push_str("</div>");
        t
    };

    let words_html = if !ctx.amount_in_words.is_empty() {
        let lbl = if s.show_advance_refund && ctx.refund_due > 0.0 {
            "Số tiền phải hoàn lại (bằng chữ)"
        } else {
            "Số tiền bằng chữ"
        };
        format!(
            r#"<div class="words"><strong>{lbl}:</strong> <em>{}</em></div>"#,
            html_escape(&ctx.amount_in_words)
        )
    } else {
        String::new()
    };

    let mut extras = String::new();
    if !ctx.bank_info.is_empty() {
        extras.push_str(&format!(
            r#"<p><strong>Thông tin chuyển khoản:</strong> {}</p>"#,
            html_escape(&ctx.bank_info)
        ));
    }
    if !ctx.terms.is_empty() {
        extras.push_str(&format!(
            r#"<p><strong>Điều khoản:</strong> {}</p>"#,
            html_escape(&ctx.terms)
        ));
    }
    if !ctx.notes.is_empty() {
        extras.push_str(&format!(
            r#"<p class="muted"><strong>Ghi chú:</strong> {}</p>"#,
            html_escape(&ctx.notes)
        ));
    }
    if !s.footer_note.is_empty() {
        extras.push_str(&format!(
            r#"<p style="text-align:center;font-weight:600;margin-top:16px">{}</p>"#,
            html_escape(s.footer_note)
        ));
    }

    let sig_img_html = if let Some((png, mime, _, _, _)) = &ctx.sig_bytes {
        format!(
            r#"<img src="data:{mime};base64,{}" alt="Signature" style="max-height:44px;object-fit:contain"><br>"#,
            b64(png)
        )
    } else if !ctx.signature_text.is_empty() {
        format!(
            r#"<div style="font-style:italic;font-size:15px;margin:10px 0">{}</div>"#,
            html_escape(&ctx.signature_text)
        )
    } else {
        r#"<div style="height:44px"></div>"#.to_owned()
    };

    let sigs_html = s
        .signatures
        .iter()
        .enumerate()
        .map(|(i, label)| {
            let body = if i == 0 {
                sig_img_html.as_str()
            } else {
                r#"<div style="height:44px"></div>"#
            };
            format!(
                r#"<div class="sig"><div><strong>{}</strong></div><div class="muted" style="font-size:12px">(Ký, ghi rõ họ tên)</div>{body}</div>"#,
                html_escape(label)
            )
        })
        .collect::<Vec<_>>()
        .join("");

    let footer_meta = if s.show_prices {
        format!("Đơn vị tiền tệ: {}. ", html_escape(cur))
    } else {
        String::new()
    };

    format!(
        r#"<!doctype html>
<html lang="vi"><head><meta charset="utf-8"><title>{title} {number}</title>
<style>
body{{font-family:'Noto Sans',system-ui,sans-serif;color:#111827;max-width:860px;margin:28px auto;padding:0 24px;line-height:1.45;font-size:14px}}
.top-bar{{height:6px;background:{accent};border-radius:3px;margin-bottom:18px}}
h1{{font-size:24px;margin:0;color:{accent};letter-spacing:.3px}}
.subtitle{{color:#4b5563;font-size:12px;margin-top:2px}}
.muted{{color:#6b7280}} .row{{display:flex;justify-content:space-between;gap:20px;align-items:flex-start}}
.grid2{{display:grid;grid-template-columns:1fr 1fr;gap:14px;margin-top:18px}}
.card{{border:1px solid #e5e7eb;border-radius:6px;padding:12px 14px;background:#fafafa}}
.label{{font-size:11px;text-transform:uppercase;color:#6b7280;letter-spacing:.4px;margin-bottom:4px}}
.party-name{{font-weight:700;font-size:15px;margin-bottom:2px}}
.stamp{{display:inline-block;border:3px solid #dc2626;color:#dc2626;font-weight:800;padding:4px 12px;border-radius:4px;transform:rotate(-6deg);font-size:13px;letter-spacing:1px;margin-top:8px}}
table{{width:100%;border-collapse:collapse;margin:20px 0 14px}}
th,td{{border:1px solid #e5e7eb;padding:8px 8px;text-align:left;vertical-align:top}}
th{{background:{accent};color:#fff;font-weight:600;font-size:13px}}
tbody tr:nth-child(even){{background:#f9fafb}}
.r{{text-align:right}} .c{{text-align:center}}
.totals{{margin-left:auto;width:340px;border:1px solid #e5e7eb;border-radius:6px;padding:8px 14px;background:#fafafa}}
.totals div{{display:flex;justify-content:space-between;padding:5px 0;border-bottom:1px dashed #e5e7eb}}
.totals div:last-child{{border-bottom:none}}
.total{{font-weight:700;font-size:16px;color:{accent};border-top:2px solid {accent}!important;margin-top:4px;padding-top:8px!important}}
.words{{margin:14px 0;padding:10px 14px;background:#f3f4f6;border-left:4px solid {accent};border-radius:3px}}
.sigs{{display:grid;grid-template-columns:repeat(auto-fit,minmax(140px,1fr));gap:16px;margin-top:28px;text-align:center}}
footer{{margin-top:32px;border-top:1px solid #e5e7eb;padding-top:10px;color:#6b7280;font-size:12px}}
</style></head><body>
<div class="top-bar"></div>
<div class="row">
  <div>{logo_html}<h1>{title}</h1><div class="subtitle">{subtitle}</div>{stamp_html}</div>
  <div style="text-align:right">{meta}</div>
</div>
<div class="grid2">{from_card}{to_card}</div>
{ship_card}
<table><thead>{thead}</thead><tbody>{tbody}</tbody></table>
{totals_html}
{words_html}
{extras}
<div class="sigs">{sigs_html}</div>
<footer>{footer_meta}Tạo bởi Omni Utility.</footer>
</body></html>"#,
        title = html_escape(&ctx.title),
        number = html_escape(&ctx.number),
        subtitle = html_escape(s.subtitle),
        meta = meta_lines.join("<br>"),
    )
}

struct PdfFontMetrics<'a> {
    face: ttf_parser::Face<'a>,
}

impl<'a> PdfFontMetrics<'a> {
    fn parse() -> Result<Self> {
        let face = ttf_parser::Face::parse(NOTO_SANS_TTF, 0)
            .map_err(|e| ToolError::new(ErrorCode::EncodeError, format!("font: {e}")))?;
        Ok(Self { face })
    }

    fn width_mm(&self, text: &str, font_size_pt: f32) -> f32 {
        let upem = f32::from(self.face.units_per_em()).max(1.0);
        let scale_mm = (font_size_pt * 0.352_777_78) / upem;
        let mut units = 0u32;
        for ch in text.chars() {
            let adv = self
                .face
                .glyph_index(ch)
                .and_then(|gid| self.face.glyph_hor_advance(gid))
                .unwrap_or((upem * 0.5) as u16);
            units = units.saturating_add(u32::from(adv));
        }
        units as f32 * scale_mm
    }

    fn wrap(&self, text: &str, max_width_mm: f32, font_size_pt: f32) -> Vec<String> {
        let mut lines = Vec::new();
        for para in text.split('\n') {
            if para.trim().is_empty() {
                lines.push(String::new());
                continue;
            }
            let mut cur = String::new();
            for word in para.split_whitespace() {
                let candidate = if cur.is_empty() {
                    word.to_owned()
                } else {
                    format!("{cur} {word}")
                };
                if self.width_mm(&candidate, font_size_pt) <= max_width_mm {
                    cur = candidate;
                } else {
                    if !cur.is_empty() {
                        lines.push(cur);
                        cur = String::new();
                    }
                    if self.width_mm(word, font_size_pt) <= max_width_mm {
                        cur = word.to_owned();
                    } else {
                        for ch in word.chars() {
                            let mut next = cur.clone();
                            next.push(ch);
                            if !cur.is_empty() && self.width_mm(&next, font_size_pt) > max_width_mm
                            {
                                lines.push(cur);
                                cur = ch.to_string();
                            } else {
                                cur = next;
                            }
                        }
                    }
                }
            }
            if !cur.is_empty() {
                lines.push(cur);
            }
        }
        if lines.is_empty() {
            lines.push(String::new());
        }
        lines
    }
}

fn pdf_rgb(r: f32, g: f32, b: f32) -> Color {
    Color::Rgb(Rgb::new(r, g, b, None))
}

#[derive(Clone, Copy)]
enum Align {
    Left,
    Right,
    Center,
}

#[derive(Clone, Copy)]
struct ColSpec {
    title: &'static str,
    width_mm: f32,
    align: Align,
}

struct PdfCanvas<'a> {
    doc: PdfDocumentReference,
    font: IndirectFontRef,
    metrics: PdfFontMetrics<'a>,
    layers: Vec<PdfLayerReference>,
    y: f32,
}

impl<'a> PdfCanvas<'a> {
    fn new(title: &str) -> Result<Self> {
        let (doc, p0, l0) = PdfDocument::new(title, Mm(210.0), Mm(297.0), "main");
        let font = doc
            .add_external_font(NOTO_SANS_TTF)
            .map_err(|e| ToolError::new(ErrorCode::EncodeError, format!("font: {e}")))?;
        let metrics = PdfFontMetrics::parse()?;
        let layer = doc.get_page(p0).get_layer(l0);
        Ok(Self {
            doc,
            font,
            metrics,
            layers: vec![layer],
            y: 282.0,
        })
    }

    fn layer(&self) -> &PdfLayerReference {
        self.layers.last().expect("page layer")
    }

    fn new_page(&mut self) {
        let (p, l) = self.doc.add_page(Mm(210.0), Mm(297.0), "main");
        self.layers.push(self.doc.get_page(p).get_layer(l));
        self.y = 282.0;
    }

    fn fill_rect(&self, x: f32, y_bot: f32, w: f32, h: f32, color: Color) {
        let layer = self.layer();
        layer.set_fill_color(color);
        layer.add_rect(
            Rect::new(Mm(x), Mm(y_bot), Mm(x + w), Mm(y_bot + h)).with_mode(PaintMode::Fill),
        );
    }

    fn stroke_rect(&self, x: f32, y_bot: f32, w: f32, h: f32, color: Color, thickness: f32) {
        let layer = self.layer();
        layer.set_outline_color(color);
        layer.set_outline_thickness(thickness);
        layer.add_rect(
            Rect::new(Mm(x), Mm(y_bot), Mm(x + w), Mm(y_bot + h)).with_mode(PaintMode::Stroke),
        );
    }

    fn text(&self, text: &str, size: f32, x: f32, y: f32, color: Color) {
        let layer = self.layer();
        layer.set_fill_color(color);
        layer.use_text(text, size, Mm(x), Mm(y), &self.font);
    }

    fn text_aligned(&self, text: &str, size: f32, pos: PdfTextBox, align: Align, color: Color) {
        let w = self.metrics.width_mm(text, size);
        let x = match align {
            Align::Left => pos.x,
            Align::Right => (pos.x + pos.w - w).max(pos.x),
            Align::Center => pos.x + (pos.w - w).max(0.0) / 2.0,
        };
        self.text(text, size, x, pos.y, color);
    }

    fn draw_image_rgb(&self, w_px: u32, h_px: u32, rgb: &[u8], bounds: PdfImageBox) -> f32 {
        let dpi = 300.0_f32;
        let nat_w_mm = (w_px as f32 / dpi) * 25.4;
        let nat_h_mm = (h_px as f32 / dpi) * 25.4;
        let scale = (bounds.max_w_mm / nat_w_mm).min(bounds.max_h_mm / nat_h_mm);
        let disp_h_mm = nat_h_mm * scale;
        let xobj = ImageXObject {
            width: Px(w_px as usize),
            height: Px(h_px as usize),
            color_space: ColorSpace::Rgb,
            bits_per_component: ColorBits::Bit8,
            interpolate: true,
            image_data: rgb.to_vec(),
            image_filter: None,
            smask: None,
            clipping_bbox: None,
        };
        let img = Image::from(xobj);
        img.add_to_layer(
            self.layer().clone(),
            ImageTransform {
                translate_x: Some(Mm(bounds.x_mm)),
                translate_y: Some(Mm(bounds.y_top_mm - disp_h_mm)),
                scale_x: Some(scale),
                scale_y: Some(scale),
                dpi: Some(dpi),
                ..ImageTransform::default()
            },
        );
        disp_h_mm
    }
}

#[derive(Clone, Copy)]
struct PdfTextBox {
    x: f32,
    w: f32,
    y: f32,
}

#[derive(Clone, Copy)]
struct PdfImageBox {
    x_mm: f32,
    y_top_mm: f32,
    max_w_mm: f32,
    max_h_mm: f32,
}

fn draw_table_header(canvas: &mut PdfCanvas, left_x: f32, cols: &[ColSpec], accent: Color) {
    let total_w: f32 = cols.iter().map(|c| c.width_mm).sum();
    let row_h = 7.5_f32;
    let y_bot = canvas.y - row_h;
    canvas.fill_rect(left_x, y_bot, total_w, row_h, accent);
    let mut cx = left_x;
    let white = pdf_rgb(1.0, 1.0, 1.0);
    for col in cols {
        canvas.text_aligned(
            col.title,
            8.5,
            PdfTextBox {
                x: cx + 1.5,
                w: col.width_mm - 3.0,
                y: y_bot + 2.4,
            },
            col.align,
            white.clone(),
        );
        cx += col.width_mm;
    }
    canvas.y = y_bot;
}

fn build_pdf(ctx: &DocContext) -> Result<Vec<u8>> {
    let s = &ctx.schema;
    let cur = &ctx.currency;
    let (ar, ag, ab) = ctx.accent_rgb;
    let accent = pdf_rgb(ar, ag, ab);
    let dark = pdf_rgb(0.07, 0.09, 0.15);
    let muted = pdf_rgb(0.42, 0.45, 0.50);
    let border = pdf_rgb(0.84, 0.86, 0.89);
    let light_bg = pdf_rgb(0.97, 0.98, 0.99);
    let zebra = pdf_rgb(0.96, 0.97, 0.98);

    let left_x = 14.0_f32;
    let right_x = 196.0_f32;
    let content_w = right_x - left_x;

    let mut c = PdfCanvas::new(&ctx.title)?;

    // Top accent stripe
    c.fill_rect(left_x, c.y, content_w, 2.2, accent.clone());
    c.y -= 6.0;

    let top_y = c.y;
    let mut left_y = top_y;
    if let Some((_, _, w, h, rgb)) = &ctx.logo_bytes {
        let used_h = c.draw_image_rgb(
            *w,
            *h,
            rgb,
            PdfImageBox {
                x_mm: left_x,
                y_top_mm: left_y + 2.0,
                max_w_mm: 34.0,
                max_h_mm: 14.0,
            },
        );
        left_y -= used_h + 2.0;
    }
    c.text(&ctx.title, 17.0, left_x, left_y - 4.0, accent.clone());
    left_y -= 9.0;
    c.text(s.subtitle, 8.5, left_x, left_y, muted.clone());
    left_y -= 5.0;

    if s.show_stamp {
        let red = pdf_rgb(0.82, 0.14, 0.14);
        let stamp_w = 38.0;
        let stamp_h = 7.0;
        c.stroke_rect(
            left_x,
            left_y - stamp_h + 1.5,
            stamp_w,
            stamp_h,
            red.clone(),
            1.1,
        );
        c.text_aligned(
            "ĐÃ THANH TOÁN",
            8.5,
            PdfTextBox {
                x: left_x,
                w: stamp_w,
                y: left_y - stamp_h + 3.4,
            },
            Align::Center,
            red,
        );
        left_y -= stamp_h + 2.0;
    }

    // Right-hand metadata lines
    let mut meta_rows: Vec<String> = vec![
        format!("{}: {}", s.number_label, ctx.number),
        format!("{}: {}", s.date_label, ctx.date),
    ];
    if !ctx.due_date.is_empty() {
        meta_rows.push(format!("{}: {}", s.due_label, ctx.due_date));
    }
    if !ctx.ref_no.is_empty() {
        meta_rows.push(format!("{}: {}", s.ref_label, ctx.ref_no));
    }
    if !ctx.method.is_empty() {
        meta_rows.push(format!("{}: {}", s.method_label, ctx.method));
    }
    if !ctx.tracking.is_empty() {
        meta_rows.push(format!("Mã vận đơn: {}", ctx.tracking));
    }
    if !ctx.box_info.is_empty() {
        meta_rows.push(format!("Số kiện: {}", ctx.box_info));
    }
    if !ctx.dimensions.is_empty() {
        meta_rows.push(format!("Kích thước: {}", ctx.dimensions));
    }
    if !ctx.reason.is_empty() {
        meta_rows.push(format!("Lý do: {}", ctx.reason));
    }
    if !ctx.attached_docs.is_empty() {
        meta_rows.push(format!("Kèm theo: {}", ctx.attached_docs));
    }
    if s.show_prices {
        meta_rows.push(format!("Tiền tệ: {}", ctx.currency));
    }
    let mut right_y = top_y - 3.0;
    for line in &meta_rows {
        for wrapped in c.metrics.wrap(line, 76.0, 8.5) {
            c.text_aligned(
                &wrapped,
                8.5,
                PdfTextBox {
                    x: 118.0,
                    w: 78.0,
                    y: right_y,
                },
                Align::Right,
                dark.clone(),
            );
            right_y -= 4.2;
        }
    }

    c.y = left_y.min(right_y) - 4.0;

    // Two-column party boxes
    let gather_party = |label: &str,
                        name: &str,
                        addr: &str,
                        phone: &str,
                        email: &str,
                        tax_id: &str,
                        dept: &str| {
        let mut lines = vec![
            (label.to_uppercase(), true, 7.5_f32),
            (name.to_owned(), false, 9.5),
        ];
        if !dept.is_empty() {
            lines.push((format!("Phòng ban: {dept}"), false, 8.2));
        }
        if !tax_id.is_empty() {
            lines.push((format!("MST: {tax_id}"), false, 8.2));
        }
        if !addr.is_empty() {
            lines.push((format!("Địa chỉ: {addr}"), false, 8.2));
        }
        if !phone.is_empty() {
            lines.push((format!("SĐT: {phone}"), false, 8.2));
        }
        if !email.is_empty() {
            lines.push((format!("Email: {email}"), false, 8.2));
        }
        lines
    };
    let box_w = (content_w - 6.0) / 2.0;
    let p_left = gather_party(
        s.from_label,
        &ctx.from_name,
        &ctx.from_addr,
        &ctx.from_phone,
        &ctx.from_email,
        &ctx.from_tax_id,
        &ctx.from_dept,
    );
    let p_right = gather_party(
        s.to_label,
        &ctx.to_name,
        &ctx.to_addr,
        &ctx.to_phone,
        &ctx.to_email,
        &ctx.to_tax_id,
        "",
    );
    let wrap_box = |entries: &[(String, bool, f32)]| -> Vec<(String, bool, f32)> {
        let mut out = Vec::new();
        for (txt, is_lbl, sz) in entries {
            for wline in c.metrics.wrap(txt, box_w - 6.0, *sz) {
                out.push((wline, *is_lbl, *sz));
            }
        }
        out
    };
    let w_left = wrap_box(&p_left);
    let w_right = wrap_box(&p_right);
    let max_lines = w_left.len().max(w_right.len()).max(2);
    let box_h = max_lines as f32 * 4.3 + 4.5;
    let box_bot = c.y - box_h;

    c.fill_rect(left_x, box_bot, box_w, box_h, light_bg.clone());
    c.stroke_rect(left_x, box_bot, box_w, box_h, border.clone(), 0.5);
    c.fill_rect(
        left_x + box_w + 6.0,
        box_bot,
        box_w,
        box_h,
        light_bg.clone(),
    );
    c.stroke_rect(
        left_x + box_w + 6.0,
        box_bot,
        box_w,
        box_h,
        border.clone(),
        0.5,
    );

    let mut py = c.y - 4.5;
    for (txt, is_lbl, sz) in &w_left {
        c.text(
            txt,
            *sz,
            left_x + 3.0,
            py,
            if *is_lbl { muted.clone() } else { dark.clone() },
        );
        py -= 4.3;
    }
    py = c.y - 4.5;
    for (txt, is_lbl, sz) in &w_right {
        c.text(
            txt,
            *sz,
            left_x + box_w + 9.0,
            py,
            if *is_lbl { muted.clone() } else { dark.clone() },
        );
        py -= 4.3;
    }
    c.y = box_bot - 4.0;

    if s.show_ship_to && !ctx.ship_to.is_empty() {
        let ship_lines = c.metrics.wrap(
            &format!("Địa chỉ giao nhận: {}", ctx.ship_to),
            content_w - 6.0,
            8.5,
        );
        let sh = ship_lines.len() as f32 * 4.2 + 4.0;
        let sb = c.y - sh;
        c.fill_rect(left_x, sb, content_w, sh, light_bg.clone());
        c.stroke_rect(left_x, sb, content_w, sh, border.clone(), 0.5);
        let mut sy = c.y - 4.2;
        for line in &ship_lines {
            c.text(line, 8.5, left_x + 3.0, sy, dark.clone());
            sy -= 4.2;
        }
        c.y = sb - 4.0;
    }

    // Table columns & rows (total width = 182 mm)
    let cols: Vec<ColSpec> = if s.show_packing_cols {
        vec![
            ColSpec {
                title: "STT",
                width_mm: 10.0,
                align: Align::Center,
            },
            ColSpec {
                title: "Mã hàng",
                width_mm: 24.0,
                align: Align::Left,
            },
            ColSpec {
                title: "Tên hàng hóa",
                width_mm: 66.0,
                align: Align::Left,
            },
            ColSpec {
                title: "ĐVT",
                width_mm: 16.0,
                align: Align::Center,
            },
            ColSpec {
                title: "SL đặt",
                width_mm: 18.0,
                align: Align::Right,
            },
            ColSpec {
                title: "SL giao",
                width_mm: 18.0,
                align: Align::Right,
            },
            ColSpec {
                title: "KL (kg)",
                width_mm: 16.0,
                align: Align::Right,
            },
            ColSpec {
                title: "Kiểm",
                width_mm: 14.0,
                align: Align::Center,
            },
        ]
    } else if s.show_category_col {
        vec![
            ColSpec {
                title: "STT",
                width_mm: 10.0,
                align: Align::Center,
            },
            ColSpec {
                title: "Ngày chi",
                width_mm: 24.0,
                align: Align::Left,
            },
            ColSpec {
                title: "Loại chi phí",
                width_mm: 36.0,
                align: Align::Left,
            },
            ColSpec {
                title: "Nội dung chi",
                width_mm: 76.0,
                align: Align::Left,
            },
            ColSpec {
                title: "Số tiền",
                width_mm: 36.0,
                align: Align::Right,
            },
        ]
    } else if s.show_date_col {
        vec![
            ColSpec {
                title: "STT",
                width_mm: 10.0,
                align: Align::Center,
            },
            ColSpec {
                title: "Ngày làm",
                width_mm: 24.0,
                align: Align::Left,
            },
            ColSpec {
                title: "Nội dung công việc",
                width_mm: 72.0,
                align: Align::Left,
            },
            ColSpec {
                title: "Số giờ",
                width_mm: 18.0,
                align: Align::Right,
            },
            ColSpec {
                title: "Đơn giá/h",
                width_mm: 28.0,
                align: Align::Right,
            },
            ColSpec {
                title: "Thành tiền",
                width_mm: 30.0,
                align: Align::Right,
            },
        ]
    } else if s.show_sku {
        vec![
            ColSpec {
                title: "STT",
                width_mm: 10.0,
                align: Align::Center,
            },
            ColSpec {
                title: "Mã hàng",
                width_mm: 24.0,
                align: Align::Left,
            },
            ColSpec {
                title: "Mô tả hàng hóa",
                width_mm: 64.0,
                align: Align::Left,
            },
            ColSpec {
                title: "ĐVT",
                width_mm: 16.0,
                align: Align::Center,
            },
            ColSpec {
                title: "SL",
                width_mm: 14.0,
                align: Align::Right,
            },
            ColSpec {
                title: "Đơn giá",
                width_mm: 26.0,
                align: Align::Right,
            },
            ColSpec {
                title: "Thành tiền",
                width_mm: 28.0,
                align: Align::Right,
            },
        ]
    } else {
        vec![
            ColSpec {
                title: "STT",
                width_mm: 10.0,
                align: Align::Center,
            },
            ColSpec {
                title: "Hạng mục",
                width_mm: 82.0,
                align: Align::Left,
            },
            ColSpec {
                title: "ĐVT",
                width_mm: 18.0,
                align: Align::Center,
            },
            ColSpec {
                title: "SL",
                width_mm: 14.0,
                align: Align::Right,
            },
            ColSpec {
                title: "Đơn giá",
                width_mm: 28.0,
                align: Align::Right,
            },
            ColSpec {
                title: "Thành tiền",
                width_mm: 30.0,
                align: Align::Right,
            },
        ]
    };

    draw_table_header(&mut c, left_x, &cols, accent.clone());

    for (idx, it) in ctx.items.iter().enumerate() {
        let cells: Vec<String> = if s.show_packing_cols {
            vec![
                format!("{}", idx + 1),
                it.sku.clone(),
                it.name.clone(),
                it.unit.clone(),
                fmt_num(it.ordered_qty),
                fmt_num(it.shipped_qty),
                fmt_num(it.weight_kg * it.shipped_qty),
                "[ ]".to_owned(),
            ]
        } else if s.show_category_col {
            let d = if it.date.is_empty() {
                ctx.date.clone()
            } else {
                it.date.clone()
            };
            vec![
                format!("{}", idx + 1),
                d,
                it.category.clone(),
                it.name.clone(),
                money(it.qty * it.price, cur),
            ]
        } else if s.show_date_col {
            let d = if it.date.is_empty() {
                ctx.date.clone()
            } else {
                it.date.clone()
            };
            vec![
                format!("{}", idx + 1),
                d,
                it.name.clone(),
                fmt_num(it.qty),
                money(it.price, cur),
                money(it.qty * it.price, cur),
            ]
        } else if s.show_sku {
            vec![
                format!("{}", idx + 1),
                it.sku.clone(),
                it.name.clone(),
                it.unit.clone(),
                fmt_num(it.qty),
                money(it.price, cur),
                money(it.qty * it.price, cur),
            ]
        } else {
            vec![
                format!("{}", idx + 1),
                it.name.clone(),
                it.unit.clone(),
                fmt_num(it.qty),
                money(it.price, cur),
                money(it.qty * it.price, cur),
            ]
        };

        let wrapped_cols: Vec<Vec<String>> = cells
            .iter()
            .zip(cols.iter())
            .map(|(txt, col)| c.metrics.wrap(txt, col.width_mm - 3.0, 8.5))
            .collect();
        let max_lines = wrapped_cols.iter().map(Vec::len).max().unwrap_or(1).max(1);
        let row_h = max_lines as f32 * 4.2 + 3.2;

        if c.y - row_h < 22.0 {
            c.new_page();
            draw_table_header(&mut c, left_x, &cols, accent.clone());
        }

        let row_bot = c.y - row_h;
        if idx % 2 == 1 {
            c.fill_rect(left_x, row_bot, content_w, row_h, zebra.clone());
        }
        c.stroke_rect(left_x, row_bot, content_w, row_h, border.clone(), 0.4);
        let mut cx = left_x;
        for (ci, (col, wlines)) in cols.iter().zip(wrapped_cols.iter()).enumerate() {
            if ci > 0 {
                c.layer().set_outline_color(border.clone());
                c.layer().set_outline_thickness(0.4);
                c.layer().add_line(Line {
                    points: vec![
                        (Point::new(Mm(cx), Mm(row_bot)), false),
                        (Point::new(Mm(cx), Mm(c.y)), false),
                    ],
                    is_closed: false,
                });
            }
            let mut ly = c.y - 4.3;
            for wl in wlines {
                c.text_aligned(
                    wl,
                    8.5,
                    PdfTextBox {
                        x: cx + 1.5,
                        w: col.width_mm - 3.0,
                        y: ly,
                    },
                    col.align,
                    dark.clone(),
                );
                ly -= 4.2;
            }
            cx += col.width_mm;
        }
        c.y = row_bot;
    }

    c.y -= 5.0;

    // Summary / Totals block
    let mut sum_rows: Vec<(String, String, bool)> = Vec::new();
    if !s.show_prices {
        sum_rows.push((
            "Tổng số mặt hàng".to_owned(),
            format!("{}", ctx.items.len()),
            false,
        ));
        sum_rows.push(("Tổng SL đặt".to_owned(), fmt_num(ctx.total_ordered), false));
        sum_rows.push(("Tổng SL giao".to_owned(), fmt_num(ctx.total_shipped), false));
        sum_rows.push((
            "Tổng trọng lượng".to_owned(),
            format!("{} kg", fmt_num(ctx.total_weight_kg)),
            true,
        ));
    } else {
        if s.show_hours_total {
            sum_rows.push((
                "Tổng số giờ".to_owned(),
                format!("{} giờ", fmt_num(ctx.total_hours)),
                false,
            ));
        }
        sum_rows.push(("Tạm tính".to_owned(), money(ctx.subtotal, cur), false));
        if s.show_discount {
            let lbl = if ctx.discount_is_amt {
                "Chiết khấu".to_owned()
            } else {
                format!("Chiết khấu ({}%)", fmt_num(ctx.discount_val))
            };
            sum_rows.push((lbl, format!("-{}", money(ctx.discount_amount, cur)), false));
        }
        if s.show_tax {
            sum_rows.push((
                format!("Thuế GTGT ({}%)", fmt_num(ctx.tax_rate)),
                money(ctx.tax, cur),
                false,
            ));
        }
        if s.show_shipping && ctx.shipping > 0.0 {
            sum_rows.push((s.shipping_label.to_owned(), money(ctx.shipping, cur), false));
        }
        sum_rows.push((s.total_label.to_owned(), money(ctx.total, cur), true));
        if s.show_paid && ctx.paid > 0.0 {
            sum_rows.push((s.paid_label.to_owned(), money(ctx.paid, cur), false));
            sum_rows.push((s.balance_label.to_owned(), money(ctx.balance, cur), true));
        }
        if s.show_cash_change && ctx.cash_given > 0.0 {
            sum_rows.push(("Khách đưa".to_owned(), money(ctx.cash_given, cur), false));
            sum_rows.push((
                "Tiền thừa trả khách".to_owned(),
                money(ctx.change_due, cur),
                true,
            ));
        }
        if s.show_advance_refund {
            sum_rows.push(("Đã tạm ứng".to_owned(), money(ctx.paid, cur), false));
            if ctx.refund_due > 0.0 {
                sum_rows.push((
                    "Số tiền phải hoàn lại".to_owned(),
                    money(ctx.refund_due, cur),
                    true,
                ));
            } else {
                sum_rows.push((
                    "Đề nghị thanh toán thêm".to_owned(),
                    money(ctx.balance, cur),
                    true,
                ));
            }
        }
    }

    let sum_h = sum_rows.len() as f32 * 5.6 + 4.0;
    if c.y - sum_h < 22.0 {
        c.new_page();
    }
    let sum_w = 88.0_f32;
    let sum_x = right_x - sum_w;
    let sum_bot = c.y - sum_h;
    c.fill_rect(sum_x, sum_bot, sum_w, sum_h, light_bg.clone());
    c.stroke_rect(sum_x, sum_bot, sum_w, sum_h, border.clone(), 0.5);
    let mut sy = c.y - 5.0;
    for (lbl, val, bold) in &sum_rows {
        let sz = if *bold { 9.5 } else { 8.5 };
        let col = if *bold { accent.clone() } else { dark.clone() };
        c.text(lbl, sz, sum_x + 3.0, sy, col.clone());
        c.text_aligned(
            val,
            sz,
            PdfTextBox {
                x: sum_x + 42.0,
                w: sum_w - 45.0,
                y: sy,
            },
            Align::Right,
            col,
        );
        sy -= 5.6;
    }
    c.y = sum_bot - 5.0;

    if !ctx.amount_in_words.is_empty() {
        let lbl = if s.show_advance_refund && ctx.refund_due > 0.0 {
            "Số tiền phải hoàn lại (bằng chữ)"
        } else {
            "Số tiền bằng chữ"
        };
        let wlines = c.metrics.wrap(
            &format!("{lbl}: {}", ctx.amount_in_words),
            content_w - 6.0,
            9.0,
        );
        let wh = wlines.len() as f32 * 4.5 + 4.0;
        if c.y - wh < 22.0 {
            c.new_page();
        }
        let wb = c.y - wh;
        c.fill_rect(left_x, wb, content_w, wh, light_bg.clone());
        c.fill_rect(left_x, wb, 1.5, wh, accent.clone());
        let mut wy = c.y - 4.6;
        for wl in &wlines {
            c.text(wl, 9.0, left_x + 4.0, wy, dark.clone());
            wy -= 4.5;
        }
        c.y = wb - 5.0;
    }

    // Bank / Terms / Notes
    for (prefix, val) in [
        ("Thông tin chuyển khoản", &ctx.bank_info),
        ("Điều khoản", &ctx.terms),
        ("Ghi chú", &ctx.notes),
    ] {
        if !val.is_empty() {
            let lines = c.metrics.wrap(&format!("{prefix}: {val}"), content_w, 8.5);
            let h = lines.len() as f32 * 4.2 + 2.0;
            if c.y - h < 22.0 {
                c.new_page();
            }
            for l in &lines {
                c.text(l, 8.5, left_x, c.y - 3.5, muted.clone());
                c.y -= 4.2;
            }
            c.y -= 1.5;
        }
    }
    if !s.footer_note.is_empty() {
        if c.y < 30.0 {
            c.new_page();
        }
        c.text_aligned(
            s.footer_note,
            9.5,
            PdfTextBox {
                x: left_x,
                w: content_w,
                y: c.y - 4.0,
            },
            Align::Center,
            accent.clone(),
        );
        c.y -= 8.0;
    }

    // Signature blocks
    if !s.signatures.is_empty() {
        if c.y < 45.0 {
            c.new_page();
        }
        c.y -= 4.0;
        let n = s.signatures.len() as f32;
        let sig_w = content_w / n;
        let sig_top = c.y;
        for (i, label) in s.signatures.iter().enumerate() {
            let sx = left_x + sig_w * i as f32;
            c.text_aligned(
                label,
                8.8,
                PdfTextBox {
                    x: sx,
                    w: sig_w,
                    y: sig_top,
                },
                Align::Center,
                dark.clone(),
            );
            c.text_aligned(
                "(Ký, ghi rõ họ tên)",
                7.5,
                PdfTextBox {
                    x: sx,
                    w: sig_w,
                    y: sig_top - 4.0,
                },
                Align::Center,
                muted.clone(),
            );
            if i == 0 {
                if let Some((_, _, w, h, rgb)) = &ctx.sig_bytes {
                    c.draw_image_rgb(
                        *w,
                        *h,
                        rgb,
                        PdfImageBox {
                            x_mm: sx + (sig_w - 28.0) / 2.0,
                            y_top_mm: sig_top - 6.0,
                            max_w_mm: 28.0,
                            max_h_mm: 14.0,
                        },
                    );
                } else if !ctx.signature_text.is_empty() {
                    c.text_aligned(
                        &ctx.signature_text,
                        9.5,
                        PdfTextBox {
                            x: sx,
                            w: sig_w,
                            y: sig_top - 14.0,
                        },
                        Align::Center,
                        accent.clone(),
                    );
                }
            }
        }
    }

    // Page footers ("Trang X / Y")
    let total_pages = c.layers.len();
    for (idx, layer) in c.layers.iter().enumerate() {
        layer.set_outline_color(border.clone());
        layer.set_outline_thickness(0.4);
        layer.add_line(Line {
            points: vec![
                (Point::new(Mm(left_x), Mm(15.0)), false),
                (Point::new(Mm(right_x), Mm(15.0)), false),
            ],
            is_closed: false,
        });
        layer.set_fill_color(muted.clone());
        layer.use_text(
            format!("Tạo bởi Omni Utility  ·  {}", ctx.date),
            7.5,
            Mm(left_x),
            Mm(10.5),
            &c.font,
        );
        let page_str = format!("Trang {} / {total_pages}", idx + 1);
        let pw = c.metrics.width_mm(&page_str, 7.5);
        layer.use_text(
            page_str,
            7.5,
            Mm((right_x - pw).max(left_x)),
            Mm(10.5),
            &c.font,
        );
    }

    c.doc
        .save_to_bytes()
        .map_err(|e| ToolError::new(ErrorCode::EncodeError, format!("PDF: {e}")))
}

/// Run a business document tool.
pub fn run(slug: &str, input: &Value, opts: &ExecuteOptions) -> Result<ToolOutput> {
    if !SLUGS.contains(&slug) {
        return Err(ToolError::new(
            ErrorCode::NotFound,
            format!("business handler không có `{slug}`"),
        ));
    }
    let default_date = effective_now_utc(opts).format("%Y-%m-%d").to_string();
    let ctx = build_context(slug, input, &default_date);
    let result = build_json(&ctx);
    let html = build_html(&ctx);
    let pdf = build_pdf(&ctx)?;
    let base =
        str_field(input, &["number", "invoice_no", "po_number", "doc_no"]).unwrap_or("document");
    Ok(ToolOutput {
        result,
        artifacts: vec![
            Artifact::new(format!("{slug}-{base}.pdf"), "application/pdf", pdf),
            Artifact::new(
                format!("{slug}-{base}.html"),
                "text/html; charset=utf-8",
                html.into_bytes(),
            ),
        ],
        warnings: Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packing_slip_has_no_prices() {
        let out = run(
            "packing-slip-generator",
            &json!({
                "number": "PK-01",
                "items": [{"sku": "SKU-1", "name": "Áo sơ mi", "ordered_qty": 10, "shipped_qty": 8, "weight_kg": 0.3, "price": 500000}]
            }),
            &ExecuteOptions::default(),
        )
        .expect("packing slip");
        assert_eq!(out.result["prices_omitted"], true);
        let html = String::from_utf8_lossy(&out.artifacts[1].bytes);
        assert!(!html.contains("500.000"));
        assert!(!html.contains("Đơn giá"));
        assert!(html.contains("SKU-1"));
        assert!(html.contains("☐"));
    }

    #[test]
    fn expense_report_refund_flips_and_po_labels() {
        let exp = run(
            "expense-report-generator",
            &json!({
                "items": [{"date": "2026-01-10", "category": "Đi lại", "name": "Vé tàu", "price": 300000}],
                "advance": 500000
            }),
            &ExecuteOptions::default(),
        )
        .expect("expense");
        assert_eq!(exp.result["status"], "refund_company");
        assert_eq!(exp.result["refund_due"], 200000.0);
        let exp_html = String::from_utf8_lossy(&exp.artifacts[1].bytes);
        assert!(exp_html.contains("Số tiền phải hoàn lại"));
        assert!(exp_html.contains("Người đề nghị"));
        assert!(exp_html.contains("Kế toán kiểm tra"));
        assert!(exp_html.contains("Người phê duyệt"));

        let po = run(
            "purchase-order-generator",
            &json!({}),
            &ExecuteOptions::default(),
        )
        .expect("po");
        let po_html = String::from_utf8_lossy(&po.artifacts[1].bytes);
        assert!(po_html.contains("Bên đặt hàng (Buyer)"));
        assert!(po_html.contains("Nhà cung cấp (Supplier)"));
    }

    #[test]
    fn all_10_slugs_pdf_extract_and_currency_and_multipage() {
        for &slug in SLUGS {
            let out = run(
                slug,
                &json!({
                    "number": "TEST-01",
                    "currency": "EUR",
                    "items": [{"sku": "A1", "name": "Dịch vụ kiểm toán tiếng Việt có dấu ă â đ ê ô ơ ư", "qty": 1, "price": 50.0, "unit": "h"}],
                    "cash_given": 100.0,
                    "circular": "200"
                }),
                &ExecuteOptions::default(),
            )
            .expect(slug);
            assert_eq!(out.artifacts.len(), 2);
            assert!(out.artifacts[0].bytes.starts_with(b"%PDF"));
            if slug != "packing-slip-generator" {
                assert_eq!(out.result["formatted"]["total"], "€50.00");
                assert_eq!(out.result["total"], 50.0);
            } else {
                let text =
                    pdf_extract::extract_text_from_mem(&out.artifacts[0].bytes).expect("pdf text");
                assert!(!text.contains("€50.00"));
                assert!(text.contains("A1"));
            }
        }

        let receipt = run(
            "receipt-generator",
            &json!({"circular": "200", "amount": 1_500_000}),
            &ExecuteOptions::default(),
        )
        .unwrap();
        let rec_html = String::from_utf8_lossy(&receipt.artifacts[1].bytes);
        assert!(rec_html.contains("ĐÃ THANH TOÁN"));
        assert!(rec_html.contains("Thủ quỹ"));

        let bill = run(
            "bill-generator",
            &json!({"items": [{"name": "Cà phê", "qty": 2, "price": 35000}], "cash_given": 100000}),
            &ExecuteOptions::default(),
        )
        .unwrap();
        assert_eq!(bill.result["change"], 30000.0);

        let many_items: Vec<Value> = (1..=50)
            .map(|i| json!({"name": format!("Hạng mục số {i} với mô tả rất dài để tự động xuống dòng trong bảng PDF nhiều trang"), "qty": i, "price": 12500}))
            .collect();
        let multi = run(
            "sales-invoice-generator",
            &json!({"items": many_items}),
            &ExecuteOptions::default(),
        )
        .unwrap();
        let doc = lopdf::Document::load_mem(&multi.artifacts[0].bytes).expect("lopdf");
        assert!(doc.get_pages().len() >= 2);
    }
}
