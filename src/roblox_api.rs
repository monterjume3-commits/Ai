//! ค้นหา Roblox API (Class / Property / Method / Event / Enum) จากดัชนีที่ฝังไว้ในไบนารี
//! ข้อมูลมาจาก data/roblox-api/api-index.min.json (ย่อจาก Full API Dump)

use serde_json::{json, Map, Value};
use std::sync::OnceLock;

static RAW: &str = include_str!("../data/roblox-api/api-index.min.json");
static INDEX: OnceLock<Value> = OnceLock::new();

fn index() -> &'static Value {
    INDEX.get_or_init(|| {
        serde_json::from_str(RAW).unwrap_or_else(|_| json!({ "classes": [], "enums": [] }))
    })
}

fn find_class<'a>(idx: &'a Value, name: &str) -> Option<&'a Value> {
    idx["classes"]
        .as_array()?
        .iter()
        .find(|c| c["n"].as_str().is_some_and(|n| n.eq_ignore_ascii_case(name)))
}

fn find_enum<'a>(idx: &'a Value, name: &str) -> Option<&'a Value> {
    idx["enums"]
        .as_array()?
        .iter()
        .find(|e| e["n"].as_str().is_some_and(|n| n.eq_ignore_ascii_case(name)))
}

/// class นี้ + superclass ไล่ขึ้นไปจนสุด
fn chain<'a>(idx: &'a Value, start: &'a Value) -> Vec<&'a Value> {
    let mut out = vec![start];
    let mut cur = start;
    for _ in 0..16 {
        let Some(sup) = cur["s"].as_str() else { break };
        if sup.is_empty() || sup.starts_with("<<<") {
            break;
        }
        match find_class(idx, sup) {
            Some(parent) => {
                out.push(parent);
                cur = parent;
            }
            None => break,
        }
    }
    out
}

fn fmt_member(m: &Value, owner: &str) -> Value {
    let mut o = Map::new();
    o.insert("name".into(), m["n"].clone());
    o.insert("memberType".into(), m["t"].clone());
    o.insert("definedIn".into(), json!(owner));
    if !m["v"].is_null() {
        o.insert("valueType".into(), m["v"].clone());
    }
    if !m["r"].is_null() {
        o.insert("returnType".into(), m["r"].clone());
    }
    if !m["p"].is_null() {
        o.insert("parameters".into(), m["p"].clone());
    }
    if !m["s"].is_null() {
        o.insert("security".into(), m["s"].clone());
    }
    if !m["g"].is_null() {
        o.insert("tags".into(), m["g"].clone());
    }
    Value::Object(o)
}

fn class_suggestions(idx: &Value, needle_lower: &str, n: usize) -> Vec<String> {
    idx["classes"]
        .as_array()
        .map(|cs| {
            cs.iter()
                .filter_map(|c| c["n"].as_str())
                .filter(|name| name.to_ascii_lowercase().contains(needle_lower))
                .take(n)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

/// tool: lookup_roblox_api
pub fn lookup(args: &Value) -> (bool, String, Value) {
    let idx = index();
    let query = args["query"].as_str().map(str::trim).unwrap_or("");
    let class_name = args["class_name"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let limit = args["limit"].as_u64().unwrap_or(15).clamp(1, 40) as usize;
    let inherited = args["include_inherited"].as_bool().unwrap_or(false);

    if query.is_empty() && class_name.is_none() {
        return (
            false,
            "ต้องระบุ query หรือ class_name".into(),
            json!({ "error": "missing_query" }),
        );
    }

    let q = query.to_ascii_lowercase();

    // 1) ระบุ class (หรือ query ตรงกับชื่อ class พอดี) -> ดู member ของ class นั้น
    let (target, filter): (Option<&str>, String) = match class_name {
        Some(c) => (Some(c), q.clone()),
        None => {
            if !query.is_empty() && find_class(idx, query).is_some() {
                (Some(query), String::new())
            } else {
                (None, q.clone())
            }
        }
    };

    if let Some(t) = target {
        let Some(cls) = find_class(idx, t) else {
            let sugg = class_suggestions(idx, &t.to_ascii_lowercase(), 8);
            return (
                false,
                format!("ไม่พบ class '{t}'"),
                json!({ "error": "class_not_found", "suggestions": sugg }),
            );
        };
        let ch = chain(idx, cls);
        // ไม่มี filter และไม่ขอ inherited -> แสดงเฉพาะ member ของ class นี้เอง
        let scan: &[&Value] = if filter.is_empty() && !inherited {
            &ch[..1]
        } else {
            &ch[..]
        };
        let mut members: Vec<Value> = Vec::new();
        let mut total = 0usize;
        for c in scan {
            let owner = c["n"].as_str().unwrap_or("");
            if let Some(ms) = c["m"].as_array() {
                for m in ms {
                    let nm = m["n"].as_str().unwrap_or("");
                    if !filter.is_empty() && !nm.to_ascii_lowercase().contains(&filter) {
                        continue;
                    }
                    total += 1;
                    if members.len() < limit {
                        members.push(fmt_member(m, owner));
                    }
                }
            }
        }
        let chain_names: Vec<&str> = ch.iter().filter_map(|c| c["n"].as_str()).collect();
        let name = cls["n"].as_str().unwrap_or(t);
        return (
            true,
            format!("{name}: พบ {total} members (แสดง {})", members.len()),
            json!({
                "class": name,
                "superclassChain": chain_names,
                "tags": cls["g"],
                "inheritedIncluded": !(filter.is_empty() && !inherited),
                "membersTotal": total,
                "membersShown": members.len(),
                "members": members,
                "hint": "ใช้ query กรองชื่อ member หรือ include_inherited=true เพื่อดู member ที่สืบทอดมา",
            }),
        );
    }

    // 2) ชื่อ Enum ตรงพอดี (รับทั้ง "Material" และ "Enum.Material")
    let enum_name = query.strip_prefix("Enum.").unwrap_or(query);
    if let Some(e) = find_enum(idx, enum_name) {
        let name = e["n"].as_str().unwrap_or(enum_name);
        let count = e["i"].as_object().map(|o| o.len()).unwrap_or(0);
        return (
            true,
            format!("Enum.{name}: {count} items"),
            json!({ "enum": name, "items": e["i"] }),
        );
    }

    // 3) ค้นหาทั่วไป: class / member / enum ที่ชื่อมีคำนี้
    let classes = class_suggestions(idx, &q, limit);
    let mut member_hits: Vec<Value> = Vec::new();
    let mut members_total = 0usize;
    if let Some(cs) = idx["classes"].as_array() {
        for c in cs {
            let owner = c["n"].as_str().unwrap_or("");
            if let Some(ms) = c["m"].as_array() {
                for m in ms {
                    let nm = m["n"].as_str().unwrap_or("");
                    if nm.to_ascii_lowercase().contains(&q) {
                        members_total += 1;
                        if member_hits.len() < limit {
                            member_hits.push(json!({
                                "class": owner,
                                "name": nm,
                                "memberType": m["t"],
                                "type": if m["v"].is_null() { m["r"].clone() } else { m["v"].clone() },
                            }));
                        }
                    }
                }
            }
        }
    }
    let enums: Vec<&str> = idx["enums"]
        .as_array()
        .map(|es| {
            es.iter()
                .filter_map(|e| e["n"].as_str())
                .filter(|n| n.to_ascii_lowercase().contains(&q))
                .take(limit)
                .collect()
        })
        .unwrap_or_default();

    if classes.is_empty() && member_hits.is_empty() && enums.is_empty() {
        return (
            true,
            format!("ไม่พบ '{query}' ใน Roblox API index"),
            json!({ "query": query, "classes": [], "members": [], "enums": [] }),
        );
    }
    (
        true,
        format!(
            "'{query}': {} classes, {members_total} members, {} enums",
            classes.len(),
            enums.len()
        ),
        json!({
            "query": query,
            "classes": classes,
            "membersTotal": members_total,
            "members": member_hits,
            "enums": enums,
            "hint": "ระบุ class_name เพื่อดูรายละเอียด member ของ class นั้น",
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn index_loads() {
        assert!(index()["classes"].as_array().is_some_and(|c| c.len() > 500));
    }

    #[test]
    fn class_overview_lists_own_members() {
        let (ok, _, out) = lookup(&json!({ "query": "Part" }));
        assert!(ok);
        assert_eq!(out["class"], "Part");
    }

    #[test]
    fn inherited_member_filter() {
        let (ok, _, out) = lookup(&json!({ "class_name": "Part", "query": "Anchored" }));
        assert!(ok);
        assert!(out["membersTotal"].as_u64().unwrap_or(0) >= 1);
    }

    #[test]
    fn enum_lookup() {
        let (ok, _, out) = lookup(&json!({ "query": "Enum.Material" }));
        assert!(ok);
        assert_eq!(out["enum"], "Material");
    }

    #[test]
    fn missing_class_suggests() {
        let (ok, _, out) = lookup(&json!({ "class_name": "Humanoi" }));
        assert!(!ok);
        assert!(out["suggestions"].is_array());
    }
}
