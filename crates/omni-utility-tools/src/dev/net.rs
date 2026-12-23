//! IP address conversion, CIDR minimal range decomposition, subnetting, IPv6, and CIDR splitting.

use crate::common::*;
use omni_utility_core::{Result, ToolError};
use serde_json::{json, Value};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::str::FromStr;

pub(super) fn is_private_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v) => {
            v.is_private() || v.is_loopback() || v.is_link_local() || v.is_unspecified()
        }
        IpAddr::V6(v) => {
            v.is_loopback() || v.is_unspecified() || (v.segments()[0] & 0xfe00) == 0xfc00
        }
    }
}

fn ipv4_class(v: Ipv4Addr) -> &'static str {
    let first = v.octets()[0];
    if first < 128 {
        "A"
    } else if first < 192 {
        "B"
    } else if first < 224 {
        "C"
    } else if first < 240 {
        "D (Multicast)"
    } else {
        "E (Reserved)"
    }
}

fn ipv4_range_info(v: Ipv4Addr) -> &'static str {
    let o = v.octets();
    if v.is_loopback() {
        "Loopback (127.0.0.0/8, RFC 1122)"
    } else if v.is_unspecified() {
        "Unspecified (0.0.0.0/8)"
    } else if v.is_link_local() {
        "Link-Local (169.254.0.0/16, RFC 3927)"
    } else if o[0] == 10 {
        "Private RFC 1918 (10.0.0.0/8)"
    } else if o[0] == 172 && (16..=31).contains(&o[1]) {
        "Private RFC 1918 (172.16.0.0/12)"
    } else if o[0] == 192 && o[1] == 168 {
        "Private RFC 1918 (192.168.0.0/16)"
    } else if o[0] == 100 && (64..=127).contains(&o[1]) {
        "CGNAT Shared Address Space (100.64.0.0/10, RFC 6598)"
    } else if v.is_multicast() {
        "Multicast (224.0.0.0/4)"
    } else {
        "Public / Global Unicast"
    }
}

fn ipv6_type(v: Ipv6Addr) -> &'static str {
    let seg = v.segments();
    if v.is_unspecified() {
        "Unspecified (::/128)"
    } else if v.is_loopback() {
        "Loopback (::1/128)"
    } else if v.to_ipv4_mapped().is_some() {
        "IPv4-mapped IPv6 (::ffff:0:0/96)"
    } else if seg[0] == 0x2001 && seg[1] == 0x0db8 {
        "Documentation (2001:db8::/32)"
    } else if (seg[0] & 0xfe00) == 0xfc00 {
        "Unique Local Address / ULA (fc00::/7)"
    } else if (seg[0] & 0xffc0) == 0xfe80 {
        "Link-Local Unicast (fe80::/10)"
    } else if (seg[0] & 0xff00) == 0xff00 {
        "Multicast (ff00::/8)"
    } else if (seg[0] & 0xe000) == 0x2000 {
        "Global Unicast (2000::/3)"
    } else {
        "Reserved / Special"
    }
}

fn expand_ipv6(v: Ipv6Addr) -> String {
    v.segments()
        .iter()
        .map(|s| format!("{s:04x}"))
        .collect::<Vec<_>>()
        .join(":")
}

fn ipv6_reverse_dns(v: Ipv6Addr) -> String {
    let hex_str: String = v.octets().iter().map(|b| format!("{b:02x}")).collect();
    let nibbles: Vec<String> = hex_str.chars().rev().map(|c| c.to_string()).collect();
    format!("{}.ip6.arpa", nibbles.join("."))
}

fn ipv6_solicited_node(v: Ipv6Addr) -> String {
    let o = v.octets();
    Ipv6Addr::new(
        0xff02,
        0,
        0,
        0,
        0,
        0x0001,
        u16::from_be_bytes([0xff, o[13]]),
        u16::from_be_bytes([o[14], o[15]]),
    )
    .to_string()
}

fn slaac_eui64(prefix64: Ipv6Addr, mac: &str) -> Option<String> {
    let hex_digits: String = mac.chars().filter(|c| c.is_ascii_hexdigit()).collect();
    if hex_digits.len() != 12 {
        return None;
    }
    let mut b = [0u8; 6];
    for i in 0..6 {
        b[i] = u8::from_str_radix(&hex_digits[i * 2..i * 2 + 2], 16).ok()?;
    }
    // Flip universal/local bit (bit 1 of byte 0) and insert FF:FE in the middle.
    b[0] ^= 0x02;
    let p = prefix64.segments();
    Some(
        Ipv6Addr::new(
            p[0],
            p[1],
            p[2],
            p[3],
            u16::from_be_bytes([b[0], b[1]]),
            u16::from_be_bytes([b[2], 0xff]),
            u16::from_be_bytes([0xfe, b[3]]),
            u16::from_be_bytes([b[4], b[5]]),
        )
        .to_string(),
    )
}

fn parse_ip_flexible(raw: &str) -> Result<IpAddr> {
    let s = raw.trim();
    if let Ok(ip) = IpAddr::from_str(s) {
        return Ok(ip);
    }
    if let Some(hex_s) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        if let Ok(n) = u32::from_str_radix(hex_s, 16) {
            return Ok(IpAddr::V4(Ipv4Addr::from(n)));
        }
        if let Ok(n) = u128::from_str_radix(hex_s, 16) {
            return Ok(IpAddr::V6(Ipv6Addr::from(n)));
        }
    }
    if s.len() == 32 && s.chars().all(|c| c == '0' || c == '1') {
        if let Ok(n) = u32::from_str_radix(s, 2) {
            return Ok(IpAddr::V4(Ipv4Addr::from(n)));
        }
    }
    if let Ok(n) = s.parse::<u32>() {
        return Ok(IpAddr::V4(Ipv4Addr::from(n)));
    }
    if let Ok(n) = s.parse::<u128>() {
        return Ok(IpAddr::V6(Ipv6Addr::from(n)));
    }
    Err(ToolError::field("ip", "IP không hợp lệ"))
}

pub(super) fn convert_ip(input: &Value) -> Result<Value> {
    let raw =
        str_field(input, &["ip", "text"]).ok_or_else(|| ToolError::field("ip", "thiếu IP"))?;
    let ip = parse_ip_flexible(raw)?;
    match ip {
        IpAddr::V4(v4) => {
            let n = u32::from(v4);
            let o = v4.octets();
            let ptr = format!("{}.{}.{}.{}.in-addr.arpa", o[3], o[2], o[1], o[0]);
            Ok(json!({
                "ip": v4.to_string(),
                "integer": n.to_string(),
                "hex": format!("0x{n:08x}"),
                "dotted_hex": format!("{:02x}.{:02x}.{:02x}.{:02x}", o[0], o[1], o[2], o[3]),
                "binary": format!("{n:032b}"),
                "dotted_binary": format!("{:08b}.{:08b}.{:08b}.{:08b}", o[0], o[1], o[2], o[3]),
                "ipv6_mapped": format!("::ffff:{:02x}{:02x}:{:02x}{:02x}", o[0], o[1], o[2], o[3]),
                "ptr": ptr,
                "class": ipv4_class(v4),
                "range_info": ipv4_range_info(v4),
                "version": 4,
                "private": is_private_ip(ip)
            }))
        }
        IpAddr::V6(v6) => {
            let n = u128::from(v6);
            Ok(json!({
                "ip": v6.to_string(),
                "expanded": expand_ipv6(v6),
                "integer": n.to_string(),
                "hex": format!("0x{n:032x}"),
                "ptr": ipv6_reverse_dns(v6),
                "type": ipv6_type(v6),
                "version": 6,
                "private": is_private_ip(ip)
            }))
        }
    }
}

fn range_to_cidrs_v4(start: u32, end: u32) -> Vec<String> {
    let mut cidrs = Vec::new();
    let mut cur = start;
    loop {
        let align_bits = if cur == 0 { 32 } else { cur.trailing_zeros() };
        let remain = u64::from(end) - u64::from(cur) + 1;
        let remain_bits = 63 - remain.leading_zeros();
        let bits = align_bits.min(remain_bits).min(32);
        let prefix = 32 - bits;
        cidrs.push(format!("{}/{prefix}", Ipv4Addr::from(cur)));
        let step = 1u64 << bits;
        if u64::from(cur) + step > u64::from(end) {
            break;
        }
        cur = (u64::from(cur) + step) as u32;
    }
    cidrs
}

fn range_to_cidrs_v6(start: u128, end: u128) -> Vec<String> {
    let mut cidrs = Vec::new();
    let mut cur = start;
    loop {
        let align_bits = if cur == 0 { 128 } else { cur.trailing_zeros() };
        let diff = end - cur;
        let remain_bits = if diff == u128::MAX {
            128
        } else {
            127 - (diff + 1).leading_zeros()
        };
        let bits = align_bits.min(remain_bits).min(128);
        let prefix = 128 - bits;
        cidrs.push(format!("{}/{prefix}", Ipv6Addr::from(cur)));
        if bits == 128 {
            break;
        }
        let step = 1u128 << bits;
        match cur.checked_add(step) {
            Some(next) if next <= end => cur = next,
            _ => break,
        }
    }
    cidrs
}

fn parse_range_bounds(input: &Value) -> Result<(IpAddr, IpAddr)> {
    if let (Some(s), Some(e)) = (str_field(input, &["start"]), str_field(input, &["end"])) {
        let a = IpAddr::from_str(s.trim())
            .map_err(|_| ToolError::field("start", "IP bắt đầu không hợp lệ"))?;
        let b = IpAddr::from_str(e.trim())
            .map_err(|_| ToolError::field("end", "IP kết thúc không hợp lệ"))?;
        return Ok((a, b));
    }
    let raw = str_field(input, &["range", "cidr", "ip", "text"])
        .ok_or_else(|| ToolError::field("range", "thiếu dải IP hoặc CIDR"))?
        .trim();
    if let Ok(net) = ipnet::IpNet::from_str(raw) {
        return Ok((net.network(), net.broadcast()));
    }
    if let Some((a, b)) = raw
        .split_once("..")
        .or_else(|| raw.split_once('-'))
        .or_else(|| raw.split_once(','))
    {
        let start = IpAddr::from_str(a.trim())
            .map_err(|_| ToolError::field("range", "IP bắt đầu không hợp lệ"))?;
        let end = IpAddr::from_str(b.trim())
            .map_err(|_| ToolError::field("range", "IP kết thúc không hợp lệ"))?;
        return Ok((start, end));
    }
    let single =
        IpAddr::from_str(raw).map_err(|_| ToolError::field("range", "dải IP không hợp lệ"))?;
    Ok((single, single))
}

pub(super) fn range_to_cidr(input: &Value) -> Result<Value> {
    let (a, b) = parse_range_bounds(input)?;
    match (a, b) {
        (IpAddr::V4(s), IpAddr::V4(e)) => {
            let (lo, hi) = (
                u32::from(s).min(u32::from(e)),
                u32::from(s).max(u32::from(e)),
            );
            let cidrs = range_to_cidrs_v4(lo, hi);
            let total = u64::from(hi) - u64::from(lo) + 1;
            Ok(json!({
                "cidrs": cidrs,
                "count": cidrs.len(),
                "start": Ipv4Addr::from(lo).to_string(),
                "end": Ipv4Addr::from(hi).to_string(),
                "total_ips": total.to_string(),
                "version": 4
            }))
        }
        (IpAddr::V6(s), IpAddr::V6(e)) => {
            let (lo, hi) = (
                u128::from(s).min(u128::from(e)),
                u128::from(s).max(u128::from(e)),
            );
            let cidrs = range_to_cidrs_v6(lo, hi);
            let total = hi.saturating_sub(lo).saturating_add(1);
            Ok(json!({
                "cidrs": cidrs,
                "count": cidrs.len(),
                "start": Ipv6Addr::from(lo).to_string(),
                "end": Ipv6Addr::from(hi).to_string(),
                "total_ips": total.to_string(),
                "version": 6
            }))
        }
        _ => Err(ToolError::field(
            "range",
            "IP bắt đầu và kết thúc phải cùng IPv4 hoặc IPv6",
        )),
    }
}

fn netmask_to_prefix_v4(mask: Ipv4Addr) -> Option<u8> {
    let n = u32::from(mask);
    let ones = n.leading_ones();
    if n == 0 {
        Some(0)
    } else if ones == 32 || (n << ones) == 0 {
        Some(ones as u8)
    } else {
        None
    }
}

fn parse_cidr_input(input: &Value, default_v6_prefix: u8) -> Result<ipnet::IpNet> {
    let raw = str_field(input, &["cidr", "ip", "range", "text"])
        .ok_or_else(|| ToolError::field("cidr", "thiếu CIDR/IP"))?
        .trim();
    if let Some(mask_str) = str_field(input, &["netmask", "mask"]) {
        let ip = IpAddr::from_str(raw).map_err(|_| ToolError::field("cidr", "IP không hợp lệ"))?;
        if let IpAddr::V4(v4) = ip {
            let mask = Ipv4Addr::from_str(mask_str.trim())
                .map_err(|_| ToolError::field("netmask", "netmask không hợp lệ"))?;
            let prefix = netmask_to_prefix_v4(mask)
                .ok_or_else(|| ToolError::field("netmask", "netmask không liên tục"))?;
            return ipnet::IpNet::new(IpAddr::V4(v4), prefix)
                .map_err(|_| ToolError::field("cidr", "CIDR không hợp lệ"));
        }
    }
    if let Some((ip_part, mask_part)) = raw.split_once(char::is_whitespace) {
        let ip = IpAddr::from_str(ip_part.trim())
            .map_err(|_| ToolError::field("cidr", "IP không hợp lệ"))?;
        if let IpAddr::V4(v4) = ip {
            let mask = Ipv4Addr::from_str(mask_part.trim())
                .map_err(|_| ToolError::field("cidr", "netmask không hợp lệ"))?;
            let prefix = netmask_to_prefix_v4(mask)
                .ok_or_else(|| ToolError::field("cidr", "netmask không liên tục"))?;
            return ipnet::IpNet::new(IpAddr::V4(v4), prefix)
                .map_err(|_| ToolError::field("cidr", "CIDR không hợp lệ"));
        }
    }
    let normalized = if raw.contains('/') {
        raw.to_owned()
    } else {
        let ip = IpAddr::from_str(raw).map_err(|_| ToolError::field("cidr", "IP không hợp lệ"))?;
        format!("{ip}/{}", if ip.is_ipv4() { 32 } else { default_v6_prefix })
    };
    ipnet::IpNet::from_str(&normalized).map_err(|_| ToolError::field("cidr", "CIDR không hợp lệ"))
}

pub(super) fn subnet_calc(input: &Value) -> Result<Value> {
    let net = parse_cidr_input(input, 64)?;
    match net {
        ipnet::IpNet::V4(v4) => {
            let prefix = v4.prefix_len();
            let total: u64 = 1u64 << (32 - u32::from(prefix));
            let net_u32 = u32::from(v4.network());
            let bcast_u32 = u32::from(v4.broadcast());
            let mask_u32 = u32::from(v4.netmask());
            let wildcard = Ipv4Addr::from(!mask_u32);
            let (first_host, last_host, usable) = match prefix {
                32 => (v4.network(), v4.network(), 1u64),
                31 => (v4.network(), v4.broadcast(), 2u64), // RFC 3021
                _ => (
                    Ipv4Addr::from(net_u32 + 1),
                    Ipv4Addr::from(bcast_u32 - 1),
                    total - 2,
                ),
            };
            Ok(json!({
                "cidr": v4.trunc().to_string(),
                "network": v4.network().to_string(),
                "broadcast": v4.broadcast().to_string(),
                "first_host": first_host.to_string(),
                "last_host": last_host.to_string(),
                "prefix": prefix,
                "netmask": v4.netmask().to_string(),
                "wildcard": wildcard.to_string(),
                "hosts": total.to_string(),
                "usable_hosts": usable.to_string(),
                "binary_network": format!("{net_u32:032b}"),
                "binary_netmask": format!("{mask_u32:032b}"),
                "class": ipv4_class(v4.network()),
                "private": is_private_ip(IpAddr::V4(v4.network()))
            }))
        }
        ipnet::IpNet::V6(v6) => ipv6_info(v6, input),
    }
}

fn ipv6_info(v6: ipnet::Ipv6Net, input: &Value) -> Result<Value> {
    let prefix = v6.prefix_len();
    let bits = 128u32.saturating_sub(u32::from(prefix));
    let hosts_str = if bits >= 128 {
        "340282366920938463463374607431768211456".to_owned()
    } else {
        (1u128 << bits).to_string()
    };
    let addr = v6.addr();
    let net_addr = v6.network();
    let last_addr = v6.broadcast();
    let mac = str_field(input, &["mac"]);
    let slaac = mac.and_then(|m| slaac_eui64(net_addr, m));
    Ok(json!({
        "ip": addr.to_string(),
        "cidr": v6.trunc().to_string(),
        "expanded": expand_ipv6(addr),
        "compressed": addr.to_string(),
        "network": net_addr.to_string(),
        "broadcast": last_addr.to_string(),
        "first_address": net_addr.to_string(),
        "last_address": last_addr.to_string(),
        "prefix": prefix,
        "netmask": v6.netmask().to_string(),
        "hosts": hosts_str,
        "type": ipv6_type(addr),
        "solicited_node_multicast": ipv6_solicited_node(addr),
        "reverse_dns": ipv6_reverse_dns(addr),
        "slaac_eui64": slaac,
        "private": is_private_ip(IpAddr::V6(addr))
    }))
}

pub(super) fn ipv6_calc(input: &Value) -> Result<Value> {
    let net = parse_cidr_input(input, 64)?;
    match net {
        ipnet::IpNet::V6(v6) => ipv6_info(v6, input),
        ipnet::IpNet::V4(v4) => {
            let mapped = v4.addr().to_ipv6_mapped();
            let v6 = ipnet::Ipv6Net::new(mapped, 96)
                .map_err(|_| ToolError::field("cidr", "không chuyển được IPv6"))?;
            ipv6_info(v6, input)
        }
    }
}

pub(super) fn split_cidr(input: &Value) -> Result<Value> {
    let net = parse_cidr_input(input, 64)?;
    let max_len = if net.addr().is_ipv4() { 32 } else { 128 };
    let new_prefix = if let Some(p) = input
        .get("target_prefix")
        .or_else(|| input.get("new_prefix"))
        .and_then(Value::as_u64)
    {
        let p = p as u8;
        if p < net.prefix_len() || p > max_len {
            return Err(ToolError::field("target_prefix", "prefix mới không hợp lệ"));
        }
        p
    } else if let Some(hosts) = input.get("hosts").and_then(Value::as_u64) {
        let needed = if net.addr().is_ipv4() {
            (hosts.max(1) + 2).next_power_of_two().trailing_zeros() as u8
        } else {
            hosts.max(1).next_power_of_two().trailing_zeros() as u8
        };
        let p = max_len.saturating_sub(needed);
        if p < net.prefix_len() {
            return Err(ToolError::field("hosts", "subnet gốc quá nhỏ"));
        }
        p
    } else {
        let parts = u64_or(input, "parts", 2).clamp(1, 1024);
        let add_bits = (parts as f64).log2().ceil() as u8;
        let p = net
            .prefix_len()
            .checked_add(add_bits)
            .ok_or_else(|| ToolError::field("parts", "không chia được"))?;
        if p > max_len {
            return Err(ToolError::field("parts", "không đủ bit để chia"));
        }
        p
    };
    let limit = u64_or(input, "parts", 1024).clamp(1, 1024) as usize;
    let subs: Vec<ipnet::IpNet> = net
        .subnets(new_prefix)
        .map_err(|_| ToolError::field("parts", "không chia được"))?
        .take(limit)
        .collect();
    let subnets: Vec<String> = subs.iter().map(ToString::to_string).collect();
    let details: Vec<Value> = subs
        .iter()
        .map(|s| match s {
            ipnet::IpNet::V4(v4) => {
                let p = v4.prefix_len();
                let total = 1u64 << (32 - u32::from(p));
                let (first, last, usable) = match p {
                    32 => (v4.network(), v4.network(), 1),
                    31 => (v4.network(), v4.broadcast(), 2),
                    _ => (
                        Ipv4Addr::from(u32::from(v4.network()) + 1),
                        Ipv4Addr::from(u32::from(v4.broadcast()) - 1),
                        total - 2,
                    ),
                };
                json!({
                    "cidr": v4.to_string(),
                    "network": v4.network().to_string(),
                    "broadcast": v4.broadcast().to_string(),
                    "first_host": first.to_string(),
                    "last_host": last.to_string(),
                    "usable_hosts": usable
                })
            }
            ipnet::IpNet::V6(v6) => json!({
                "cidr": v6.to_string(),
                "network": v6.network().to_string(),
                "last_address": v6.broadcast().to_string()
            }),
        })
        .collect();
    Ok(json!({
        "subnets": subnets,
        "count": subnets.len(),
        "prefix": new_prefix,
        "details": details
    }))
}
