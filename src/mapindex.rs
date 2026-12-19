//! ดัชนีค้นหาผลสแกนแมพ (Roblox DataModel)
//!
//! เดิมทุกครั้งที่ AI เรียกเครื่องมือค้นหา ระบบต้องโหลด `snapshot_json` ก้อนใหญ่จากฐานข้อมูล
//! แล้ว parse ทั้งก้อน จากนั้นเดินต้นไม้ทีละ node และทุกการสแกนจะเขียนทับ JSON ทั้งก้อนเสมอ
//!
//! โมดูลนี้เก็บผลสแกนเป็นตาราง `map_nodes` (หนึ่งแถวต่อหนึ่ง instance) แยกตามแมพ (`place_key`)
//! เพื่อให้
//!   * ค้นหาด้วย SQL ได้ทันที (ชื่อ / ClassName / Service / พิกัด) โดยไม่ต้อง parse snapshot
//!   * ผลสแกนที่เหมือนเดิมไม่ถูกเขียนซ้ำ (เทียบ hash) และสแกนที่เปลี่ยนจะอัปเดตเฉพาะ node ที่ต่างไป
//!   * หลายแชทที่เล่นแมพเดียวกันใช้ข้อมูลชุดเดียวกัน และเลี่ยงการสั่งสแกนซ้ำภายในช่วง TTL

use crate::models::{ChatSummary, RobloxCommand, RobloxGameInfo};
use crate::store::{map_command, AppStore};
use anyhow::Result;
use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};
use std::collections::hash_map::DefaultHasher;
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};

/// ค่าเริ่มต้นของอายุผลสแกนที่ถือว่า "ยังใหม่พอ" (วินาที) — ตั้ง 0 เพื่อปิดการใช้แคช
pub const DEFAULT_SCAN_CACHE_TTL_SECS: u64 = 300;

pub const MAP_SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS map_scans (
    place_key TEXT PRIMARY KEY,
    chat_id TEXT NOT NULL,
    snapshot_hash TEXT NOT NULL,
    node_count INTEGER NOT NULL DEFAULT 0,
    truncated INTEGER NOT NULL DEFAULT 0,
    max_depth INTEGER NOT NULL DEFAULT 0,
    max_nodes INTEGER NOT NULL DEFAULT 0,
    scan_count INTEGER NOT NULL DEFAULT 1,
    scanned_at TEXT NOT NULL,
    changed_at TEXT NOT NULL,
    snapshot_json TEXT
);

CREATE TABLE IF NOT EXISTS map_nodes (
    place_key TEXT NOT NULL,
    path_lc TEXT NOT NULL,
    path TEXT NOT NULL,
    name TEXT NOT NULL,
    name_lc TEXT NOT NULL,
    class_name TEXT NOT NULL,
    class_lc TEXT NOT NULL,
    parent_lc TEXT NOT NULL,
    service_lc TEXT NOT NULL,
    depth INTEGER NOT NULL,
    child_count INTEGER NOT NULL DEFAULT 0,
    truncated INTEGER NOT NULL DEFAULT 0,
    x REAL,
    y REAL,
    z REAL,
    props_json TEXT,
    node_hash TEXT NOT NULL,
    PRIMARY KEY (place_key, path_lc)
) WITHOUT ROWID;

CREATE TABLE IF NOT EXISTS map_scripts (
    place_key TEXT NOT NULL,
    path_lc TEXT NOT NULL,
    path TEXT NOT NULL,
    name TEXT NOT NULL,
    class_name TEXT NOT NULL,
    source TEXT NOT NULL,
    bytes INTEGER NOT NULL DEFAULT 0,
    hash TEXT NOT NULL,
    run_id TEXT NOT NULL DEFAULT '',
    origin TEXT NOT NULL DEFAULT 'studio',
    updated_at TEXT NOT NULL,
    PRIMARY KEY (place_key, path_lc)
) WITHOUT ROWID;

CREATE TABLE IF NOT EXISTS map_script_versions (
    place_key TEXT NOT NULL,
    path_lc TEXT NOT NULL,
    version INTEGER NOT NULL,
    source TEXT NOT NULL,
    bytes INTEGER NOT NULL DEFAULT 0,
    hash TEXT NOT NULL,
    origin TEXT NOT NULL DEFAULT 'studio',
    created_at TEXT NOT NULL,
    PRIMARY KEY (place_key, path_lc, version)
) WITHOUT ROWID;

CREATE INDEX IF NOT EXISTS idx_map_nodes_class ON map_nodes(place_key, class_lc);
CREATE INDEX IF NOT EXISTS idx_map_nodes_parent ON map_nodes(place_key, parent_lc);
CREATE INDEX IF NOT EXISTS idx_map_nodes_service ON map_nodes(place_key, service_lc);
CREATE INDEX IF NOT EXISTS idx_map_nodes_x ON map_nodes(place_key, x);
"#;

/// คีย์ของแมพ: ใช้ PlaceId ถ้ามี ไม่งั้นใช้ GameId ไม่งั้นผูกกับแชทนั้นๆ
pub fn place_key_for(chat_id: &str, game: Option<&RobloxGameInfo>) -> String {
    fn valid(s: &str) -> bool {
        let t = s.trim();
        !t.is_empty() && t != "0"
    }
    if let Some(g) = game {
        if valid(&g.place_id) {
            return format!("place:{}", g.place_id.trim());
        }
        if valid(&g.game_id) {
            return format!("game:{}", g.game_id.trim());
        }
    }
    format!("chat:{chat_id}")
}

// ───────────────────────── hashing ─────────────────────────

fn hash_value(v: &Value, h: &mut DefaultHasher, top: bool) {
    match v {
        Value::Null => 0u8.hash(h),
        Value::Bool(b) => {
            1u8.hash(h);
            b.hash(h);
        }
        Value::Number(n) => {
            2u8.hash(h);
            n.to_string().hash(h);
        }
        Value::String(s) => {
            3u8.hash(h);
            s.hash(h);
        }
        Value::Array(a) => {
            4u8.hash(h);
            a.len().hash(h);
            for x in a {
                hash_value(x, h, false);
            }
        }
        Value::Object(m) => {
            5u8.hash(h);
            // เรียง key เพื่อให้ hash คงที่ แม้ฝั่ง Roblox จะส่ง key มาคนละลำดับ
            let mut keys: Vec<&String> = m.keys().collect();
            keys.sort();
            for k in keys {
                // capturedAt เปลี่ยนทุกครั้งที่สแกน จึงไม่นับ ไม่งั้น hash จะไม่มีวันซ้ำ
                if top && k == "capturedAt" {
                    continue;
                }
                k.hash(h);
                hash_value(&m[k], h, false);
            }
        }
    }
}

/// hash เนื้อหาของ snapshot (ไม่รวมเวลาที่สแกน)
pub fn hash_snapshot(snapshot: &Value) -> String {
    let mut h = DefaultHasher::new();
    hash_value(snapshot, &mut h, true);
    format!("{:016x}", h.finish())
}

// ───────────────────────── flatten ─────────────────────────

struct Row {
    path_lc: String,
    path: String,
    name: String,
    class_name: String,
    parent_lc: String,
    service_lc: String,
    depth: i64,
    child_count: i64,
    truncated: bool,
    x: Option<f64>,
    y: Option<f64>,
    z: Option<f64>,
    props: Option<String>,
    hash: String,
}

fn num_i64(v: &Value) -> Option<i64> {
    v.as_i64().or_else(|| v.as_f64().map(|f| f as i64))
}

fn row_hash(class: &str, name: &str, child_count: i64, truncated: bool, props: Option<&str>) -> String {
    let mut h = DefaultHasher::new();
    class.hash(&mut h);
    name.hash(&mut h);
    child_count.hash(&mut h);
    truncated.hash(&mut h);
    props.hash(&mut h);
    format!("{:016x}", h.finish())
}

/// แตก snapshot เป็นแถวแบนๆ พร้อมชุดของ "parent ที่ได้ children ครบ"
/// (ใช้ตัดสินว่า node ไหนที่หายไปจากการสแกนครั้งนี้ ถูกลบจริงในเกม ไม่ใช่แค่สแกนไม่ถึง)
fn flatten_snapshot(snapshot: &Value) -> (Vec<Row>, HashSet<String>) {
    let mut rows = Vec::new();
    let mut complete = HashSet::new();
    let Some(svcs) = snapshot["services"].as_array() else {
        return (rows, complete);
    };
    for svc in svcs {
        let name = svc["name"].as_str().unwrap_or("").to_string();
        if name.is_empty() {
            continue;
        }
        let path = svc["path"]
            .as_str()
            .map(String::from)
            .unwrap_or_else(|| format!("game.{name}"));
        let path_lc = path.to_ascii_lowercase();
        let service_lc = name.to_ascii_lowercase();
        let accessible = svc["accessible"].as_bool().unwrap_or(false);
        let truncated = svc["truncated"].as_bool().unwrap_or(false);
        let kids = svc["children"].as_array();
        let child_count = kids.map(|k| k.len()).unwrap_or(0) as i64;
        let props = json!({ "__accessible": accessible }).to_string();
        rows.push(Row {
            hash: row_hash("Service", &name, child_count, truncated, Some(props.as_str())),
            path_lc: path_lc.clone(),
            path: path.clone(),
            name,
            class_name: "Service".into(),
            parent_lc: "game".into(),
            service_lc: service_lc.clone(),
            depth: 0,
            child_count,
            truncated,
            x: None,
            y: None,
            z: None,
            props: Some(props),
        });
        if accessible && !truncated {
            complete.insert(path_lc.clone());
        }
        if let Some(kids) = kids {
            for c in kids {
                flatten_node(c, &path, &path_lc, &service_lc, 1, &mut rows, &mut complete);
            }
        }
    }
    (rows, complete)
}

fn flatten_node(
    node: &Value,
    parent_path: &str,
    parent_lc: &str,
    service_lc: &str,
    depth: i64,
    rows: &mut Vec<Row>,
    complete: &mut HashSet<String>,
) {
    let name = node["name"].as_str().unwrap_or("").to_string();
    let path = node["path"]
        .as_str()
        .map(String::from)
        .unwrap_or_else(|| format!("{parent_path}.{name}"));
    let path_lc = path.to_ascii_lowercase();
    let class_name = node["className"].as_str().unwrap_or("Instance").to_string();
    let truncated = node["truncated"].as_bool().unwrap_or(false);
    let kids = node["children"].as_array();
    let captured = kids.map(|k| k.len()).unwrap_or(0) as i64;
    let child_count = num_i64(&node["childCount"]).unwrap_or(captured);

    let props_val = node.get("properties").filter(|p| p.as_object().map(|o| !o.is_empty()).unwrap_or(false));
    let props = props_val.map(|p| p.to_string());
    let (mut x, mut y, mut z) = (None, None, None);
    if let Some(pos) = props_val.and_then(|p| p.get("Position")).and_then(|p| p.as_object()) {
        x = pos.get("x").and_then(|v| v.as_f64());
        y = pos.get("y").and_then(|v| v.as_f64());
        z = pos.get("z").and_then(|v| v.as_f64());
        if x.is_none() || y.is_none() || z.is_none() {
            x = None;
            y = None;
            z = None;
        }
    }

    if !truncated && captured >= child_count {
        complete.insert(path_lc.clone());
    }

    rows.push(Row {
        hash: row_hash(&class_name, &name, child_count, truncated, props.as_deref()),
        path_lc: path_lc.clone(),
        path: path.clone(),
        name,
        class_name,
        parent_lc: parent_lc.to_string(),
        service_lc: service_lc.to_string(),
        depth,
        child_count,
        truncated,
        x,
        y,
        z,
        props,
    });

    if let Some(kids) = kids {
        for c in kids {
            flatten_node(c, &path, &path_lc, service_lc, depth + 1, rows, complete);
        }
    }
}

// ───────────────────────── index write ─────────────────────────

#[derive(Debug, Clone, Default)]
pub struct IndexStats {
    pub total: usize,
    pub added: usize,
    pub updated: usize,
    pub removed: usize,
}

fn like_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        if matches!(ch, '\\' | '%' | '_') {
            out.push('\\');
        }
        out.push(ch);
    }
    out
}

/// อัปเดตตาราง map_nodes แบบ incremental: เพิ่ม/แก้เฉพาะแถวที่ hash ต่าง และลบเฉพาะ node ที่
/// หายไปจาก parent ที่สแกนได้ครบ (การสแกนที่ตื้นกว่าเดิมจะไม่ลบข้อมูลลึกที่เคยเก็บไว้)
fn index_rows(conn: &mut Connection, place_key: &str, snapshot: &Value) -> Result<IndexStats> {
    let (rows, complete) = flatten_snapshot(snapshot);
    let tx = conn.transaction()?;

    let mut existing: HashMap<String, (String, String)> = HashMap::new();
    {
        let mut st =
            tx.prepare("SELECT path_lc, node_hash, parent_lc FROM map_nodes WHERE place_key = ?1")?;
        let it = st.query_map(params![place_key], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?))
        })?;
        for x in it {
            let (k, h, p) = x?;
            existing.insert(k, (h, p));
        }
    }

    let mut seen: HashSet<String> = HashSet::with_capacity(rows.len());
    let (mut added, mut updated, mut removed) = (0usize, 0usize, 0usize);
    {
        let mut upsert = tx.prepare(
            "INSERT OR REPLACE INTO map_nodes
             (place_key, path_lc, path, name, name_lc, class_name, class_lc, parent_lc, service_lc,
              depth, child_count, truncated, x, y, z, props_json, node_hash)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)",
        )?;
        for r in &rows {
            // path ซ้ำกัน (ชื่อพี่น้องซ้ำ) ในสแกนเดียวกัน: เก็บตัวแรกตัวเดียว
            if !seen.insert(r.path_lc.clone()) {
                continue;
            }
            match existing.get(&r.path_lc) {
                Some((h, _)) if *h == r.hash => continue,
                Some(_) => updated += 1,
                None => added += 1,
            }
            upsert.execute(params![
                place_key,
                r.path_lc,
                r.path,
                r.name,
                r.name.to_ascii_lowercase(),
                r.class_name,
                r.class_name.to_ascii_lowercase(),
                r.parent_lc,
                r.service_lc,
                r.depth,
                r.child_count,
                r.truncated as i64,
                r.x,
                r.y,
                r.z,
                r.props,
                r.hash,
            ])?;
        }
    }

    let gone: Vec<&String> = existing
        .iter()
        .filter(|(k, (_, parent))| !seen.contains(*k) && complete.contains(parent))
        .map(|(k, _)| k)
        .collect();
    if !gone.is_empty() {
        let mut del = tx.prepare(
            "DELETE FROM map_nodes WHERE place_key = ?1 AND (path_lc = ?2 OR path_lc LIKE ?3 ESCAPE '\\')",
        )?;
        for k in gone {
            let pattern = format!("{}.%", like_escape(k));
            removed += del.execute(params![place_key, k, pattern])?;
        }
    }

    tx.commit()?;
    Ok(IndexStats {
        total: seen.len(),
        added,
        updated,
        removed,
    })
}

// ───────────────────────── public API ─────────────────────────

pub struct IngestOutcome {
    pub chat: Option<ChatSummary>,
    /// false = ผลสแกนเหมือนครั้งก่อนทุกประการ ไม่มีการเขียนข้อมูลซ้ำ
    pub changed: bool,
    pub index: Option<IndexStats>,
}

#[derive(Debug, Clone)]
pub struct MapMeta {
    pub node_count: i64,
    pub truncated: bool,
    pub max_depth: i64,
    pub max_nodes: i64,
    pub scan_count: i64,
    pub scanned_at: String,
    pub changed_at: String,
}

impl MapMeta {
    pub fn age_secs(&self) -> i64 {
        age_secs_of(&self.scanned_at).unwrap_or(i64::MAX)
    }
}

pub struct ScanReuse {
    pub age_secs: i64,
    pub node_count: i64,
    /// true = คัดลอกผลสแกนของแมพนี้ (จากแชทอื่น) เข้ามาในแชทนี้
    pub seeded: bool,
}

fn age_secs_of(ts: &str) -> Option<i64> {
    let t = chrono::DateTime::parse_from_rfc3339(ts).ok()?;
    Some(
        Utc::now()
            .signed_duration_since(t.with_timezone(&Utc))
            .num_seconds()
            .max(0),
    )
}

struct MapNode {
    path_lc: String,
    path: String,
    name: String,
    class_name: String,
    depth: i64,
    child_count: i64,
    truncated: bool,
    x: Option<f64>,
    y: Option<f64>,
    z: Option<f64>,
    props: Option<String>,
}

const NODE_COLS: &str =
    "path_lc, path, name, class_name, depth, child_count, truncated, x, y, z, props_json";

fn read_node(r: &rusqlite::Row<'_>) -> rusqlite::Result<MapNode> {
    Ok(MapNode {
        path_lc: r.get(0)?,
        path: r.get(1)?,
        name: r.get(2)?,
        class_name: r.get(3)?,
        depth: r.get(4)?,
        child_count: r.get(5)?,
        truncated: r.get::<_, i64>(6)? != 0,
        x: r.get(7)?,
        y: r.get(8)?,
        z: r.get(9)?,
        props: r.get(10)?,
    })
}

/// ผลลัพธ์ย่อของ node ในรูปแบบเดียวกับที่เครื่องมือเดิมคืนให้ AI
fn node_brief(n: &MapNode) -> Value {
    let mut v = json!({
        "name": n.name,
        "className": n.class_name,
        "path": n.path,
        "childCount": n.child_count,
    });
    if let (Some(x), Some(y), Some(z)) = (n.x, n.y, n.z) {
        v["position"] = json!({ "x": x, "y": y, "z": z });
    }
    if let Some(p) = n.props.as_deref() {
        if let Ok(pv) = serde_json::from_str::<Value>(p) {
            if let Some(sz) = pv.get("Size") {
                v["size"] = sz.clone();
            }
        }
    }
    v
}

fn children_rows(conn: &Connection, place_key: &str, parent_lc: &str, limit: i64) -> Result<Vec<MapNode>> {
    let sql = format!(
        "SELECT {NODE_COLS} FROM map_nodes WHERE place_key = ?1 AND parent_lc = ?2 AND depth >= 1
         ORDER BY name_lc, path_lc LIMIT ?3"
    );
    let mut st = conn.prepare_cached(&sql)?;
    let rows = st.query_map(params![place_key, parent_lc, limit], read_node)?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}

fn project(
    conn: &Connection,
    place_key: &str,
    node: &MapNode,
    remaining: usize,
    budget: &mut usize,
) -> Result<Option<Value>> {
    if *budget == 0 {
        return Ok(None);
    }
    *budget -= 1;
    let mut obj = node_brief(node);
    if remaining > 0 && node.child_count > 0 {
        let kids = children_rows(conn, place_key, &node.path_lc, 150)?;
        let mut sub = Vec::new();
        for c in &kids {
            match project(conn, place_key, c, remaining - 1, budget)? {
                Some(item) => sub.push(item),
                None => break,
            }
        }
        if !sub.is_empty() {
            obj["children"] = Value::Array(sub);
        }
    }
    Ok(Some(obj))
}

impl AppStore {
    /// สร้างดัชนีให้แชทเก่าที่มี snapshot อยู่แล้วแต่ยังไม่เคยถูก index (เรียกครั้งเดียวตอนเปิดแอป)
    pub(crate) fn backfill_map_index(&self) -> Result<usize> {
        let mut conn = self.conn.lock().expect("db lock");
        let mut todo: Vec<(String, Option<String>, String)> = Vec::new();
        {
            let mut st = conn.prepare(
                "SELECT id, game_json, snapshot_json FROM chats
                 WHERE snapshot_json IS NOT NULL ORDER BY snapshot_updated_at DESC",
            )?;
            let it = st.query_map([], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?, r.get::<_, String>(2)?))
            })?;
            for x in it {
                todo.push(x?);
            }
        }
        let mut done = 0usize;
        let mut handled: HashSet<String> = HashSet::new();
        for (chat_id, game_json, snap_str) in todo {
            let game: Option<RobloxGameInfo> = game_json.and_then(|s| serde_json::from_str(&s).ok());
            let place_key = place_key_for(&chat_id, game.as_ref());
            // แชทที่ใหม่ที่สุดของแต่ละแมพมาก่อน (เรียงตาม snapshot_updated_at DESC) — ใช้ตัวแรกพอ
            if !handled.insert(place_key.clone()) {
                continue;
            }
            let has: bool = conn
                .query_row(
                    "SELECT 1 FROM map_scans WHERE place_key = ?1",
                    params![&place_key],
                    |_| Ok(true),
                )
                .optional()?
                .unwrap_or(false);
            if has {
                continue;
            }
            let Ok(snap) = serde_json::from_str::<Value>(&snap_str) else {
                continue;
            };
            let hash = hash_snapshot(&snap);
            let stats = index_rows(&mut conn, &place_key, &snap)?;
            let now = Utc::now().to_rfc3339();
            conn.execute(
                "UPDATE chats SET snapshot_hash = ?1 WHERE id = ?2",
                params![hash, chat_id],
            )?;
            conn.execute(
                "INSERT OR REPLACE INTO map_scans
                 (place_key, chat_id, snapshot_hash, node_count, truncated, max_depth, max_nodes,
                  scan_count, scanned_at, changed_at, snapshot_json)
                 VALUES (?1, ?2, ?3, ?4, ?5, 0, 0, 1, ?6, ?6, ?7)",
                params![
                    place_key,
                    chat_id,
                    hash,
                    stats.total as i64,
                    snap["stats"]["truncated"].as_bool().unwrap_or(false) as i64,
                    now,
                    snap_str,
                ],
            )?;
            done += 1;
        }
        Ok(done)
    }

    /// รับผลสแกนใหม่: ถ้าเหมือนเดิมไม่เขียนซ้ำ ถ้าต่างก็อัปเดต snapshot ของแชท + ดัชนีค้นหา
    pub fn ingest_snapshot(
        &self,
        chat_id: &str,
        snapshot: &Value,
        scan_depth: u32,
        scan_nodes: u32,
    ) -> Result<IngestOutcome> {
        let hash = hash_snapshot(snapshot);
        let now = Utc::now().to_rfc3339();
        let index: Option<IndexStats>;
        let changed: bool;
        {
            let mut conn = self.conn.lock().expect("db lock");
            let row: Option<(Option<String>, Option<String>)> = conn
                .query_row(
                    "SELECT game_json, snapshot_hash FROM chats WHERE id = ?1",
                    params![chat_id],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?;
            let Some((game_json, chat_hash)) = row else {
                return Ok(IngestOutcome {
                    chat: None,
                    changed: false,
                    index: None,
                });
            };
            let game: Option<RobloxGameInfo> = game_json.and_then(|s| serde_json::from_str(&s).ok());
            let place_key = place_key_for(chat_id, game.as_ref());
            let place_hash: Option<String> = conn
                .query_row(
                    "SELECT snapshot_hash FROM map_scans WHERE place_key = ?1",
                    params![&place_key],
                    |r| r.get(0),
                )
                .optional()?;

            let unchanged = chat_hash.as_deref() == Some(hash.as_str())
                && place_hash.as_deref() == Some(hash.as_str());
            if unchanged {
                conn.execute(
                    "UPDATE chats SET snapshot_updated_at = ?1, last_heartbeat_at = ?1 WHERE id = ?2",
                    params![now, chat_id],
                )?;
                conn.execute(
                    "UPDATE map_scans SET scanned_at = ?1, scan_count = scan_count + 1 WHERE place_key = ?2",
                    params![now, place_key],
                )?;
                changed = false;
                index = None;
            } else {
                let snap_str = serde_json::to_string(snapshot)?;
                conn.execute(
                    "UPDATE chats SET snapshot_json = ?1, snapshot_hash = ?2, snapshot_updated_at = ?3,
                     last_heartbeat_at = ?3, updated_at = ?3 WHERE id = ?4",
                    params![snap_str, hash, now, chat_id],
                )?;
                let stats = index_rows(&mut conn, &place_key, snapshot)?;
                conn.execute(
                    "INSERT INTO map_scans
                     (place_key, chat_id, snapshot_hash, node_count, truncated, max_depth, max_nodes,
                      scan_count, scanned_at, changed_at, snapshot_json)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 1, ?8, ?8, ?9)
                     ON CONFLICT(place_key) DO UPDATE SET
                        chat_id = excluded.chat_id,
                        snapshot_hash = excluded.snapshot_hash,
                        node_count = excluded.node_count,
                        truncated = excluded.truncated,
                        max_depth = excluded.max_depth,
                        max_nodes = excluded.max_nodes,
                        scan_count = scan_count + 1,
                        scanned_at = excluded.scanned_at,
                        changed_at = excluded.changed_at,
                        snapshot_json = excluded.snapshot_json",
                    params![
                        place_key,
                        chat_id,
                        hash,
                        snapshot["stats"]["totalNodes"]
                            .as_i64()
                            .unwrap_or(stats.total as i64),
                        snapshot["stats"]["truncated"].as_bool().unwrap_or(false) as i64,
                        scan_depth as i64,
                        scan_nodes as i64,
                        now,
                        snap_str,
                    ],
                )?;
                changed = true;
                index = Some(stats);
            }
        }
        let chat = self.get_chat(chat_id)?.map(|(s, _)| s);
        Ok(IngestOutcome { chat, changed, index })
    }

    pub fn place_key_of_chat(&self, chat_id: &str) -> Result<Option<String>> {
        let conn = self.conn.lock().expect("db lock");
        let row: Option<Option<String>> = conn
            .query_row(
                "SELECT game_json FROM chats WHERE id = ?1",
                params![chat_id],
                |r| r.get(0),
            )
            .optional()?;
        Ok(row.map(|gj| {
            let game: Option<RobloxGameInfo> = gj.and_then(|s| serde_json::from_str(&s).ok());
            place_key_for(chat_id, game.as_ref())
        }))
    }

    pub fn map_meta(&self, place_key: &str) -> Result<Option<MapMeta>> {
        let conn = self.conn.lock().expect("db lock");
        conn.query_row(
            "SELECT node_count, truncated, max_depth, max_nodes, scan_count, scanned_at, changed_at
             FROM map_scans WHERE place_key = ?1",
            params![place_key],
            |r| {
                Ok(MapMeta {
                    node_count: r.get(0)?,
                    truncated: r.get::<_, i64>(1)? != 0,
                    max_depth: r.get(2)?,
                    max_nodes: r.get(3)?,
                    scan_count: r.get(4)?,
                    scanned_at: r.get(5)?,
                    changed_at: r.get(6)?,
                })
            },
        )
        .optional()
        .map_err(Into::into)
    }

    /// ถ้าแมพนี้มีผลสแกนที่ใหม่พอและครอบคลุม depth/nodes ที่ขอ → ไม่ต้องสแกนใหม่
    /// (ถ้าผลสแกนอยู่ในแชทอื่นของแมพเดียวกัน จะคัดลอกเข้ามาให้แชทนี้)
    pub fn try_reuse_scan(
        &self,
        chat_id: &str,
        depth: u32,
        nodes: u32,
        ttl_secs: u64,
    ) -> Result<Option<ScanReuse>> {
        if ttl_secs == 0 {
            return Ok(None);
        }
        let conn = self.conn.lock().expect("db lock");
        let row: Option<(Option<String>, Option<String>)> = conn
            .query_row(
                "SELECT game_json, snapshot_hash FROM chats WHERE id = ?1",
                params![chat_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let Some((game_json, chat_hash)) = row else {
            return Ok(None);
        };
        let game: Option<RobloxGameInfo> = game_json.and_then(|s| serde_json::from_str(&s).ok());
        let place_key = place_key_for(chat_id, game.as_ref());

        let meta: Option<(String, i64, i64, i64, String)> = conn
            .query_row(
                "SELECT snapshot_hash, node_count, max_depth, max_nodes, scanned_at
                 FROM map_scans WHERE place_key = ?1",
                params![&place_key],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
            )
            .optional()?;
        let Some((hash, node_count, md, mn, scanned_at)) = meta else {
            return Ok(None);
        };
        let Some(age) = age_secs_of(&scanned_at) else {
            return Ok(None);
        };
        if age as u64 > ttl_secs || md < depth as i64 || mn < nodes as i64 {
            return Ok(None);
        }
        if chat_hash.as_deref() == Some(hash.as_str()) {
            return Ok(Some(ScanReuse {
                age_secs: age,
                node_count,
                seeded: false,
            }));
        }
        let snap_row: Option<Option<String>> = conn
            .query_row(
                "SELECT snapshot_json FROM map_scans WHERE place_key = ?1",
                params![&place_key],
                |r| r.get(0),
            )
            .optional()?;
        let Some(snap) = snap_row.flatten() else {
            return Ok(None);
        };
        let now = Utc::now().to_rfc3339();
        conn.execute(
            "UPDATE chats SET snapshot_json = ?1, snapshot_hash = ?2, snapshot_updated_at = ?3,
             updated_at = ?4 WHERE id = ?5",
            params![snap, hash, scanned_at, now, chat_id],
        )?;
        Ok(Some(ScanReuse {
            age_secs: age,
            node_count,
            seeded: true,
        }))
    }

    /// สแกนที่ถูกสั่งไปแล้วและยังรอผลอยู่ — ใช้รวมคำสั่งสแกนที่ซ้ำกันให้เหลืออันเดียว
    pub fn find_inflight_scan(&self, chat_id: &str, max_age_secs: i64) -> Result<Option<RobloxCommand>> {
        let conn = self.conn.lock().expect("db lock");
        let cmd = conn
            .query_row(
                "SELECT id, chat_id, cmd_type, payload_json, status, result_json, created_at, updated_at
                 FROM commands
                 WHERE chat_id = ?1 AND cmd_type = 'scan' AND status IN ('queued', 'dispatched')
                 ORDER BY created_at DESC LIMIT 1",
                params![chat_id],
                map_command,
            )
            .optional()?;
        Ok(cmd.filter(|c| age_secs_of(&c.created_at).map(|a| a <= max_age_secs).unwrap_or(false)))
    }

    // ───────────── queries ─────────────

    /// ค้นหาด้วยชื่อ/path (substring) + ClassName + Service — คืน (จำนวนที่ตรงทั้งหมด, รายการ)
    pub fn map_search(
        &self,
        place_key: &str,
        query: &str,
        class_filter: &str,
        service_filter: &str,
        limit: usize,
    ) -> Result<(usize, Vec<Value>)> {
        let q = query.trim().to_ascii_lowercase();
        let c = class_filter.trim().to_ascii_lowercase();
        let s = service_filter.trim().to_ascii_lowercase();
        let q_like = format!("%{}%", like_escape(&q));
        let c_like = format!("%{}%", like_escape(&c));
        let s_like = format!("%{}%", like_escape(&s));
        const WHERE: &str = "place_key = ?1 AND depth >= 1
            AND (?2 = '' OR name_lc LIKE ?3 ESCAPE '\\' OR path_lc LIKE ?3 ESCAPE '\\')
            AND (?4 = '' OR class_lc LIKE ?5 ESCAPE '\\')
            AND (?6 = '' OR service_lc LIKE ?7 ESCAPE '\\')";

        let conn = self.conn.lock().expect("db lock");
        let total: i64 = conn.query_row(
            &format!("SELECT COUNT(*) FROM map_nodes WHERE {WHERE}"),
            params![place_key, q, q_like, c, c_like, s, s_like],
            |r| r.get(0),
        )?;
        let sql = format!(
            "SELECT {NODE_COLS} FROM map_nodes WHERE {WHERE}
             ORDER BY (name_lc = ?2) DESC, depth ASC, path_lc ASC LIMIT ?8"
        );
        let mut st = conn.prepare(&sql)?;
        let rows = st.query_map(
            params![place_key, q, q_like, c, c_like, s, s_like, limit as i64],
            read_node,
        )?;
        let mut out = Vec::new();
        for r in rows {
            out.push(node_brief(&r?));
        }
        Ok((total as usize, out))
    }

    /// ดู node หนึ่งตัวพร้อมลูกหลานตามความลึกที่กำหนด (path ต้องเป็นตัวพิมพ์เล็กและขึ้นต้นด้วย game.)
    pub fn map_inspect(
        &self,
        place_key: &str,
        path_lc: &str,
        depth: usize,
        max_children: usize,
    ) -> Result<Option<(String, Value)>> {
        let conn = self.conn.lock().expect("db lock");
        let sql = format!("SELECT {NODE_COLS} FROM map_nodes WHERE place_key = ?1 AND path_lc = ?2");
        let node = conn
            .query_row(&sql, params![place_key, path_lc], read_node)
            .optional()?;
        let Some(node) = node else {
            return Ok(None);
        };
        let kids_rows = children_rows(&conn, place_key, &node.path_lc, 150)?;
        let mut budget = max_children;
        let mut kids: Vec<Value> = Vec::new();
        for c in &kids_rows {
            if let Some(v) = project(&conn, place_key, c, depth, &mut budget)? {
                kids.push(v);
            }
        }
        let props: Value = node
            .props
            .as_deref()
            .and_then(|p| serde_json::from_str(p).ok())
            .unwrap_or(Value::Null);

        if node.depth == 0 {
            let summary = format!("ตรวจ {} (service, {} children)", node.path, kids.len());
            return Ok(Some((
                summary,
                json!({
                    "type": "service",
                    "name": node.name,
                    "path": node.path,
                    "accessible": props.get("__accessible").cloned().unwrap_or(Value::Bool(true)),
                    "truncated": node.truncated,
                    "children": kids,
                }),
            )));
        }
        let summary = format!("ตรวจ {} [{}]", node.path, node.class_name);
        Ok(Some((
            summary,
            json!({
                "name": node.name,
                "className": node.class_name,
                "path": node.path,
                "depth": node.depth,
                "childCount": node.child_count,
                "truncated": node.truncated,
                "properties": props,
                "children": kids,
            }),
        )))
    }

    /// สรุปจำนวนแต่ละ ClassName (+ ตัวอย่าง path ของคลาสสำคัญ)
    pub fn map_class_stats(
        &self,
        place_key: &str,
        service_filter: &str,
        interesting: &[&str],
    ) -> Result<(usize, Vec<(String, usize)>, Vec<(String, Vec<String>)>)> {
        let s = service_filter.trim().to_ascii_lowercase();
        let s_like = format!("%{}%", like_escape(&s));
        let conn = self.conn.lock().expect("db lock");

        let mut st = conn.prepare(
            "SELECT class_name, COUNT(*) FROM map_nodes
             WHERE place_key = ?1 AND depth >= 1 AND (?2 = '' OR service_lc LIKE ?3 ESCAPE '\\')
             GROUP BY class_name ORDER BY COUNT(*) DESC, class_name ASC",
        )?;
        let rows = st.query_map(params![place_key, s, s_like], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)? as usize))
        })?;
        let mut counts = Vec::new();
        let mut total = 0usize;
        for r in rows {
            let (c, n) = r?;
            total += n;
            counts.push((c, n));
        }

        let mut samples = Vec::new();
        let mut sst = conn.prepare(
            "SELECT path FROM map_nodes
             WHERE place_key = ?1 AND depth >= 1 AND class_name = ?2
               AND (?3 = '' OR service_lc LIKE ?4 ESCAPE '\\')
             ORDER BY path_lc LIMIT 12",
        )?;
        for cls in interesting {
            if !counts.iter().any(|(c, _)| c == cls) {
                continue;
            }
            let paths = sst.query_map(params![place_key, cls, s, s_like], |r| r.get::<_, String>(0))?;
            let mut v = Vec::new();
            for p in paths {
                v.push(p?);
            }
            samples.push((cls.to_string(), v));
        }
        Ok((total, counts, samples))
    }

    /// หา instance ที่อยู่ใกล้จุด (x,y,z) — ใช้ bounding box กรองด้วย index ก่อนค่อยคำนวณระยะจริง
    pub fn map_nearby(
        &self,
        place_key: &str,
        origin: (f64, f64, f64),
        radius: f64,
        class_filter: &str,
        limit: usize,
    ) -> Result<(usize, Vec<Value>)> {
        let c = class_filter.trim().to_ascii_lowercase();
        let c_like = format!("%{}%", like_escape(&c));
        let conn = self.conn.lock().expect("db lock");
        let mut st = conn.prepare(
            "SELECT name, class_name, path, x, y, z FROM map_nodes
             WHERE place_key = ?1 AND x BETWEEN ?2 AND ?3 AND y BETWEEN ?4 AND ?5 AND z BETWEEN ?6 AND ?7
               AND (?8 = '' OR class_lc LIKE ?9 ESCAPE '\\')",
        )?;
        let rows = st.query_map(
            params![
                place_key,
                origin.0 - radius,
                origin.0 + radius,
                origin.1 - radius,
                origin.1 + radius,
                origin.2 - radius,
                origin.2 + radius,
                c,
                c_like
            ],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, f64>(3)?,
                    r.get::<_, f64>(4)?,
                    r.get::<_, f64>(5)?,
                ))
            },
        )?;
        let mut found: Vec<(f64, Value)> = Vec::new();
        for r in rows {
            let (name, cls, path, x, y, z) = r?;
            let (dx, dy, dz) = (x - origin.0, y - origin.1, z - origin.2);
            let dist = (dx * dx + dy * dy + dz * dz).sqrt();
            if dist <= radius {
                found.push((
                    dist,
                    json!({
                        "name": name,
                        "className": cls,
                        "path": path,
                        "distance": (dist * 100.0).round() / 100.0,
                        "position": { "x": x, "y": y, "z": z },
                    }),
                ));
            }
        }
        found.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        let total = found.len();
        Ok((total, found.into_iter().take(limit).map(|(_, v)| v).collect()))
    }

    // ───────────────────────── เข้าไปอ่าน / โหลด ─────────────────────────

    /// รายการ node ลูกของ path ที่ระบุ (ว่าง = รายการ Service ทั้งหมด) ใช้ไล่เปิดอ่านทีละชั้น
    pub fn map_children(&self, place_key: &str, path: &str, limit: i64) -> Result<Vec<Value>> {
        let conn = self.conn.lock().expect("db lock");
        let parent_lc = path.trim().to_ascii_lowercase();
        let rows = if parent_lc.is_empty() {
            let sql = format!(
                "SELECT {NODE_COLS} FROM map_nodes WHERE place_key = ?1 AND depth = 0
                 ORDER BY name_lc LIMIT ?2"
            );
            let mut st = conn.prepare(&sql)?;
            let it = st.query_map(params![place_key, limit], read_node)?;
            let mut v = Vec::new();
            for r in it {
                v.push(r?);
            }
            v
        } else {
            children_rows(&conn, place_key, &parent_lc, limit)?
        };
        Ok(rows.iter().map(node_brief).collect())
    }

    /// อ่าน node เดียวแบบเต็ม (รวม properties ทั้งหมด) พร้อมรายการลูกระดับถัดไป
    pub fn map_node_detail(&self, place_key: &str, path: &str) -> Result<Option<Value>> {
        let conn = self.conn.lock().expect("db lock");
        let path_lc = path.trim().to_ascii_lowercase();
        let sql = format!("SELECT {NODE_COLS} FROM map_nodes WHERE place_key = ?1 AND path_lc = ?2");
        let node = conn
            .query_row(&sql, params![place_key, path_lc], read_node)
            .optional()?;
        let Some(n) = node else {
            return Ok(None);
        };
        let kids = children_rows(&conn, place_key, &n.path_lc, 500)?;
        let props: Value = n
            .props
            .as_deref()
            .and_then(|p| serde_json::from_str(p).ok())
            .unwrap_or(Value::Null);
        Ok(Some(json!({
            "name": n.name,
            "className": n.class_name,
            "path": n.path,
            "depth": n.depth,
            "childCount": n.child_count,
            "truncated": n.truncated,
            "position": match (n.x, n.y, n.z) {
                (Some(x), Some(y), Some(z)) => json!({ "x": x, "y": y, "z": z }),
                _ => Value::Null,
            },
            "properties": props,
            "children": kids.iter().map(node_brief).collect::<Vec<_>>(),
        })))
    }

    /// ดึงทุก node ของแมพ (หรือเฉพาะใต้ path ที่ระบุ) สำหรับดาวน์โหลด เรียงตาม path
    fn export_rows(&self, place_key: &str, under: &str) -> Result<Vec<MapNode>> {
        let conn = self.conn.lock().expect("db lock");
        let under_lc = under.trim().to_ascii_lowercase();
        let sql = format!(
            "SELECT {NODE_COLS} FROM map_nodes WHERE place_key = ?1 ORDER BY path_lc"
        );
        let mut st = conn.prepare(&sql)?;
        let it = st.query_map(params![place_key], read_node)?;
        let mut out = Vec::new();
        for r in it {
            let n = r?;
            if under_lc.is_empty()
                || n.path_lc == under_lc
                || n.path_lc.starts_with(&format!("{under_lc}."))
            {
                out.push(n);
            }
        }
        Ok(out)
    }

    /// สร้างไฟล์ดาวน์โหลด: format = json | csv | txt → (เนื้อไฟล์, content-type, นามสกุล)
    pub fn map_export(
        &self,
        place_key: &str,
        under: &str,
        format: &str,
    ) -> Result<Option<(String, &'static str, &'static str)>> {
        let rows = self.export_rows(place_key, under)?;
        if rows.is_empty() {
            return Ok(None);
        }
        match format {
            "csv" => {
                let mut out = String::from("\u{feff}path,name,className,depth,childCount,x,y,z\n");
                for n in &rows {
                    let f = |o: Option<f64>| o.map(|v| v.to_string()).unwrap_or_default();
                    out.push_str(&format!(
                        "{},{},{},{},{},{},{},{}\n",
                        csv_cell(&n.path),
                        csv_cell(&n.name),
                        csv_cell(&n.class_name),
                        n.depth,
                        n.child_count,
                        f(n.x),
                        f(n.y),
                        f(n.z)
                    ));
                }
                Ok(Some((out, "text/csv; charset=utf-8", "csv")))
            }
            "txt" => {
                let mut out = String::new();
                for n in &rows {
                    let indent = "  ".repeat(n.depth.max(0) as usize);
                    out.push_str(&format!("{indent}{} [{}]", n.name, n.class_name));
                    if let (Some(x), Some(y), Some(z)) = (n.x, n.y, n.z) {
                        out.push_str(&format!(" @ ({x:.1}, {y:.1}, {z:.1})"));
                    }
                    out.push('\n');
                }
                Ok(Some((out, "text/plain; charset=utf-8", "txt")))
            }
            _ => {
                let nodes: Vec<Value> = rows
                    .iter()
                    .map(|n| {
                        let mut v = node_brief(n);
                        v["depth"] = json!(n.depth);
                        if let Some(p) = n.props.as_deref().and_then(|p| serde_json::from_str::<Value>(p).ok()) {
                            v["properties"] = p;
                        }
                        v
                    })
                    .collect();
                let doc = json!({
                    "place_key": place_key,
                    "exported_at": Utc::now().to_rfc3339(),
                    "node_count": nodes.len(),
                    "nodes": nodes,
                });
                Ok(Some((
                    serde_json::to_string_pretty(&doc)?,
                    "application/json; charset=utf-8",
                    "json",
                )))
            }
        }
    }
}

/// ผลการบันทึกสคริปต์หนึ่งชุด
#[derive(Default, Clone, Copy)]
pub struct ScriptUpsert {
    pub added: usize,
    pub updated: usize,
    pub unchanged: usize,
    pub removed: usize,
    pub total: usize,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PutOutcome {
    Added,
    Updated,
    Unchanged,
}

/// เก็บเวอร์ชันย้อนหลังต่อสคริปต์สูงสุดกี่เวอร์ชัน
const MAX_SCRIPT_VERSIONS: i64 = 50;

fn script_hash(class: &str, source: &str) -> String {
    let mut h = DefaultHasher::new();
    class.hash(&mut h);
    source.hash(&mut h);
    format!("{:016x}", h.finish())
}

fn latest_script_version(conn: &Connection, place_key: &str, path_lc: &str) -> Result<i64> {
    Ok(conn.query_row(
        "SELECT COALESCE(MAX(version), 0) FROM map_script_versions WHERE place_key = ?1 AND path_lc = ?2",
        params![place_key, path_lc],
        |r| r.get::<_, i64>(0),
    )?)
}

/// เขียนสคริปต์หนึ่งตัว: ถ้าเนื้อหาเปลี่ยนจะเพิ่มเวอร์ชันใหม่ ถ้าเหมือนเดิมไม่เขียนซ้ำ
#[allow(clippy::too_many_arguments)]
fn put_script(
    conn: &Connection,
    place_key: &str,
    path: &str,
    name: &str,
    class: &str,
    source: &str,
    origin: &str,
    run_id: &str,
    now: &str,
) -> Result<(PutOutcome, i64)> {
    let path_lc = path.to_ascii_lowercase();
    let hash = script_hash(class, source);
    let prev: Option<String> = conn
        .query_row(
            "SELECT hash FROM map_scripts WHERE place_key = ?1 AND path_lc = ?2",
            params![place_key, path_lc],
            |r| r.get(0),
        )
        .optional()?;
    if prev.as_deref() == Some(hash.as_str()) {
        if !run_id.is_empty() {
            conn.execute(
                "UPDATE map_scripts SET run_id = ?3 WHERE place_key = ?1 AND path_lc = ?2",
                params![place_key, path_lc, run_id],
            )?;
        }
        let v = latest_script_version(conn, place_key, &path_lc)?;
        return Ok((PutOutcome::Unchanged, v));
    }
    conn.execute(
        "INSERT OR REPLACE INTO map_scripts
         (place_key, path_lc, path, name, class_name, source, bytes, hash, run_id, origin, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        params![
            place_key,
            path_lc,
            path,
            name,
            class,
            source,
            source.len() as i64,
            hash,
            run_id,
            origin,
            now
        ],
    )?;
    let version = latest_script_version(conn, place_key, &path_lc)? + 1;
    conn.execute(
        "INSERT INTO map_script_versions
         (place_key, path_lc, version, source, bytes, hash, origin, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![place_key, path_lc, version, source, source.len() as i64, hash, origin, now],
    )?;
    conn.execute(
        "DELETE FROM map_script_versions WHERE place_key = ?1 AND path_lc = ?2 AND version <= ?3",
        params![place_key, path_lc, version - MAX_SCRIPT_VERSIONS],
    )?;
    let outcome = if prev.is_some() { PutOutcome::Updated } else { PutOutcome::Added };
    Ok((outcome, version))
}

impl AppStore {
    // ───────────────────────── ที่เก็บสคริปต์ ─────────────────────────

    /// บันทึกสคริปต์ที่ Studio plugin ส่งมา (เกมของผู้ใช้เอง) เป็นชุดๆ
    /// `run_id` เดียวกันทุกชุดในการส่งครั้งเดียว; เมื่อ `finish = true` สคริปต์จาก Studio ที่ไม่ได้อยู่ในการส่งรอบนี้จะถูกลบ
    /// (สคริปต์ที่ AI เขียน / ผู้ใช้เขียนเองไม่ถูกแตะ)
    pub fn scripts_upsert(
        &self,
        place_key: &str,
        items: &[Value],
        run_id: &str,
        finish: bool,
    ) -> Result<ScriptUpsert> {
        let conn = self.conn.lock().expect("db lock");
        let tx = conn.unchecked_transaction()?;
        let now = Utc::now().to_rfc3339();
        let mut out = ScriptUpsert::default();
        for it in items {
            let path = it["path"].as_str().unwrap_or("").trim();
            if path.is_empty() {
                continue;
            }
            let source = it["source"].as_str().unwrap_or("");
            let class = it["className"].as_str().unwrap_or("Script");
            let name = it["name"]
                .as_str()
                .map(String::from)
                .unwrap_or_else(|| path.rsplit('.').next().unwrap_or(path).to_string());
            let (outcome, _) =
                put_script(&tx, place_key, path, &name, class, source, "studio", run_id, &now)?;
            match outcome {
                PutOutcome::Added => out.added += 1,
                PutOutcome::Updated => out.updated += 1,
                PutOutcome::Unchanged => out.unchanged += 1,
            }
        }
        if finish && !run_id.is_empty() {
            let gone: Vec<String> = {
                let mut st = tx.prepare(
                    "SELECT path_lc FROM map_scripts
                     WHERE place_key = ?1 AND origin = 'studio' AND run_id <> ?2",
                )?;
                let rows = st.query_map(params![place_key, run_id], |r| r.get::<_, String>(0))?;
                let v = rows.collect::<std::result::Result<Vec<String>, _>>()?;
                v
            };
            for p in &gone {
                tx.execute(
                    "DELETE FROM map_scripts WHERE place_key = ?1 AND path_lc = ?2",
                    params![place_key, p],
                )?;
                tx.execute(
                    "DELETE FROM map_script_versions WHERE place_key = ?1 AND path_lc = ?2",
                    params![place_key, p],
                )?;
            }
            out.removed = gone.len();
        }
        out.total = tx.query_row(
            "SELECT COUNT(*) FROM map_scripts WHERE place_key = ?1",
            params![place_key],
            |r| r.get::<_, i64>(0),
        )? as usize;
        tx.commit()?;
        Ok(out)
    }

    /// บันทึกสคริปต์ที่ AI เขียนหรือผู้ใช้เขียน/แก้เอง → (สถานะ, เลขเวอร์ชันล่าสุด)
    #[allow(clippy::too_many_arguments)]
    pub fn script_save(
        &self,
        place_key: &str,
        path: &str,
        name: &str,
        class: &str,
        source: &str,
        origin: &str,
    ) -> Result<(&'static str, i64)> {
        let conn = self.conn.lock().expect("db lock");
        let tx = conn.unchecked_transaction()?;
        let now = Utc::now().to_rfc3339();
        let (outcome, version) =
            put_script(&tx, place_key, path, name, class, source, origin, "", &now)?;
        tx.commit()?;
        let status = match outcome {
            PutOutcome::Added => "added",
            PutOutcome::Updated => "updated",
            PutOutcome::Unchanged => "unchanged",
        };
        Ok((status, version))
    }

    /// ลบสคริปต์หนึ่งตัวพร้อมประวัติเวอร์ชันทั้งหมด
    pub fn script_delete(&self, place_key: &str, path: &str) -> Result<bool> {
        let conn = self.conn.lock().expect("db lock");
        let path_lc = path.trim().to_ascii_lowercase();
        conn.execute(
            "DELETE FROM map_script_versions WHERE place_key = ?1 AND path_lc = ?2",
            params![place_key, path_lc],
        )?;
        let n = conn.execute(
            "DELETE FROM map_scripts WHERE place_key = ?1 AND path_lc = ?2",
            params![place_key, path_lc],
        )?;
        Ok(n > 0)
    }

    /// รายการสคริปต์ที่เก็บไว้ (ไม่รวมซอร์ส) กรองด้วยชื่อ/พาธ/คลาส/ที่มาได้
    pub fn scripts_list(&self, place_key: &str, q: &str) -> Result<Vec<Value>> {
        let conn = self.conn.lock().expect("db lock");
        let mut st = conn.prepare(
            "SELECT s.path, s.name, s.class_name, s.bytes, s.updated_at, s.origin,
                    (SELECT COUNT(*) FROM map_script_versions v
                      WHERE v.place_key = s.place_key AND v.path_lc = s.path_lc)
             FROM map_scripts s WHERE s.place_key = ?1 ORDER BY s.path_lc LIMIT 20000",
        )?;
        let it = st.query_map(params![place_key], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, i64>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, String>(5)?,
                r.get::<_, i64>(6)?,
            ))
        })?;
        let q = q.trim().to_lowercase();
        let mut out = Vec::new();
        for r in it {
            let (path, name, class, bytes, at, origin, versions) = r?;
            if q.is_empty()
                || path.to_lowercase().contains(&q)
                || class.to_lowercase().contains(&q)
                || origin.to_lowercase() == q
            {
                out.push(json!({
                    "path": path, "name": name, "className": class,
                    "bytes": bytes, "updatedAt": at, "origin": origin,
                    "versions": versions,
                }));
            }
        }
        Ok(out)
    }

    /// อ่านสคริปต์หนึ่งตัวพร้อมซอร์ส
    pub fn scripts_get(&self, place_key: &str, path: &str) -> Result<Option<Value>> {
        let conn = self.conn.lock().expect("db lock");
        let path_lc = path.trim().to_ascii_lowercase();
        let row = conn
            .query_row(
                "SELECT path, name, class_name, source, bytes, updated_at, origin FROM map_scripts
                 WHERE place_key = ?1 AND path_lc = ?2",
                params![place_key, path_lc],
                |r| {
                    Ok(json!({
                        "path": r.get::<_, String>(0)?,
                        "name": r.get::<_, String>(1)?,
                        "className": r.get::<_, String>(2)?,
                        "source": r.get::<_, String>(3)?,
                        "bytes": r.get::<_, i64>(4)?,
                        "updatedAt": r.get::<_, String>(5)?,
                        "origin": r.get::<_, String>(6)?,
                    }))
                },
            )
            .optional()?;
        let Some(mut v) = row else {
            return Ok(None);
        };
        v["version"] = json!(latest_script_version(&conn, place_key, &path_lc)?);
        Ok(Some(v))
    }

    /// ประวัติเวอร์ชันของสคริปต์ (ใหม่สุดก่อน ไม่รวมซอร์ส)
    pub fn script_versions(&self, place_key: &str, path: &str) -> Result<Vec<Value>> {
        let conn = self.conn.lock().expect("db lock");
        let mut st = conn.prepare(
            "SELECT version, bytes, origin, created_at FROM map_script_versions
             WHERE place_key = ?1 AND path_lc = ?2 ORDER BY version DESC",
        )?;
        let it = st.query_map(params![place_key, path.trim().to_ascii_lowercase()], |r| {
            Ok(json!({
                "version": r.get::<_, i64>(0)?,
                "bytes": r.get::<_, i64>(1)?,
                "origin": r.get::<_, String>(2)?,
                "createdAt": r.get::<_, String>(3)?,
            }))
        })?;
        let mut out = Vec::new();
        for r in it {
            out.push(r?);
        }
        Ok(out)
    }

    /// อ่านซอร์สของเวอร์ชันที่ระบุ
    pub fn script_version_get(&self, place_key: &str, path: &str, version: i64) -> Result<Option<Value>> {
        let conn = self.conn.lock().expect("db lock");
        let path_lc = path.trim().to_ascii_lowercase();
        let meta: Option<(String, String)> = conn
            .query_row(
                "SELECT path, name FROM map_scripts WHERE place_key = ?1 AND path_lc = ?2",
                params![place_key, path_lc],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let Some((real_path, name)) = meta else {
            return Ok(None);
        };
        conn.query_row(
            "SELECT source, bytes, origin, created_at FROM map_script_versions
             WHERE place_key = ?1 AND path_lc = ?2 AND version = ?3",
            params![place_key, path_lc, version],
            |r| {
                Ok(json!({
                    "path": real_path,
                    "name": name,
                    "version": version,
                    "source": r.get::<_, String>(0)?,
                    "bytes": r.get::<_, i64>(1)?,
                    "origin": r.get::<_, String>(2)?,
                    "createdAt": r.get::<_, String>(3)?,
                }))
            },
        )
        .optional()
        .map_err(Into::into)
    }

    /// ไฟล์ดาวน์โหลดทั้งที่เก็บ: format = lua (รวมไฟล์เดียว) | json
    pub fn scripts_export(
        &self,
        place_key: &str,
        format: &str,
    ) -> Result<Option<(String, &'static str, &'static str)>> {
        let conn = self.conn.lock().expect("db lock");
        let mut st = conn.prepare(
            "SELECT path, class_name, source, origin FROM map_scripts WHERE place_key = ?1 ORDER BY path_lc",
        )?;
        let rows: Vec<(String, String, String, String)> = st
            .query_map(params![place_key], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
            })?
            .collect::<std::result::Result<_, _>>()?;
        if rows.is_empty() {
            return Ok(None);
        }
        if format == "json" {
            let arr: Vec<Value> = rows
                .iter()
                .map(|(p, c, s, o)| json!({ "path": p, "className": c, "origin": o, "source": s }))
                .collect();
            let doc = json!({
                "place_key": place_key,
                "exported_at": Utc::now().to_rfc3339(),
                "script_count": arr.len(),
                "scripts": arr,
            });
            return Ok(Some((
                serde_json::to_string_pretty(&doc)?,
                "application/json; charset=utf-8",
                "json",
            )));
        }
        let mut out = String::new();
        for (i, (p, c, s, o)) in rows.iter().enumerate() {
            out.push_str(&format!(
                "--==[ {c} #{} ]==--\n-- Path: {p}\n-- Origin: {o}\n{s}\n\n",
                i + 1
            ));
        }
        Ok(Some((out, "text/plain; charset=utf-8", "lua")))
    }
}

fn csv_cell(s: &str) -> String {
    if s.contains(['"', ',', '\n', '\r']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(name: &str, path: &str, class: &str, pos: Option<(f64, f64, f64)>, kids: Vec<Value>) -> Value {
        let mut props = json!({});
        if let Some((x, y, z)) = pos {
            props["Position"] = json!({ "x": x, "y": y, "z": z });
            props["Size"] = json!({ "x": 4, "y": 1, "z": 4 });
        }
        json!({
            "name": name, "path": path, "className": class,
            "childCount": kids.len(), "properties": props, "children": kids,
        })
    }

    fn snap(captured_at: u64, extra: bool) -> Value {
        let mut zone_kids = vec![node("Gate", "game.Workspace.Map.Gate", "Part", Some((10.0, 5.0, 10.0)), vec![])];
        if extra {
            zone_kids.push(node("Chest", "game.Workspace.Map.Chest", "Model", Some((12.0, 5.0, 11.0)), vec![]));
        }
        json!({
            "capturedAt": captured_at,
            "services": [
                { "name": "Workspace", "path": "game.Workspace", "accessible": true, "children": [
                    node("Map", "game.Workspace.Map", "Folder", None, zone_kids) ] },
                { "name": "Lighting", "path": "game.Lighting", "accessible": true, "children": [] }
            ],
            "stats": { "totalNodes": 3, "accessibleServices": 2, "inaccessibleServices": 0, "truncated": false }
        })
    }

    fn chat_with_game(store: &AppStore) -> ChatSummary {
        let chat = store.create_chat(Some("t"), None, None).unwrap();
        store
            .set_chat_connected(
                &chat.id,
                None,
                Some(&RobloxGameInfo {
                    game_id: "1".into(),
                    place_id: "777".into(),
                    name: "Demo".into(),
                    creator: "".into(),
                }),
                "test",
            )
            .unwrap();
        chat
    }

    #[test]
    fn hash_ignores_captured_at_and_key_order() {
        assert_eq!(hash_snapshot(&snap(1, false)), hash_snapshot(&snap(999, false)));
        assert_ne!(hash_snapshot(&snap(1, false)), hash_snapshot(&snap(1, true)));
    }

    #[test]
    fn ingest_indexes_dedups_and_searches() {
        let store = AppStore::open_in_memory().unwrap();
        let chat = chat_with_game(&store);
        let pk = store.place_key_of_chat(&chat.id).unwrap().unwrap();
        assert_eq!(pk, "place:777");

        let first = store.ingest_snapshot(&chat.id, &snap(1, false), 3, 300).unwrap();
        assert!(first.changed);
        assert_eq!(first.index.as_ref().unwrap().added, 4); // Workspace, Map, Gate, Lighting

        // สแกนซ้ำที่เหมือนเดิม → ไม่เขียนซ้ำ
        let again = store.ingest_snapshot(&chat.id, &snap(2, false), 3, 300).unwrap();
        assert!(!again.changed);
        assert!(again.index.is_none());
        assert_eq!(store.map_meta(&pk).unwrap().unwrap().scan_count, 2);

        // ค้นหา
        let (total, hits) = store.map_search(&pk, "gate", "", "", 10).unwrap();
        assert_eq!(total, 1);
        assert_eq!(hits[0]["path"], "game.Workspace.Map.Gate");
        assert_eq!(hits[0]["position"]["x"], 10.0);
        assert_eq!(hits[0]["size"]["x"], 4);
        let (total, _) = store.map_search(&pk, "", "model", "workspace", 10).unwrap();
        assert_eq!(total, 0);

        // มีของเพิ่ม → อัปเดตเฉพาะที่เปลี่ยน (Map childCount เปลี่ยน + Chest เพิ่ม)
        let third = store.ingest_snapshot(&chat.id, &snap(3, true), 3, 300).unwrap();
        let st = third.index.unwrap();
        assert_eq!((st.added, st.updated, st.removed), (1, 1, 0));
        let (total, _) = store.map_search(&pk, "", "model", "workspace", 10).unwrap();
        assert_eq!(total, 1);

        // ของหายไปจาก parent ที่สแกนครบ → ถูกลบออกจากดัชนี
        let fourth = store.ingest_snapshot(&chat.id, &snap(4, false), 3, 300).unwrap();
        assert_eq!(fourth.index.unwrap().removed, 1);
        assert_eq!(store.map_search(&pk, "chest", "", "", 10).unwrap().0, 0);
    }

    #[test]
    fn inspect_nearby_and_class_stats_use_index() {
        let store = AppStore::open_in_memory().unwrap();
        let chat = chat_with_game(&store);
        let pk = store.place_key_of_chat(&chat.id).unwrap().unwrap();
        store.ingest_snapshot(&chat.id, &snap(1, true), 3, 300).unwrap();

        let (_, v) = store.map_inspect(&pk, "game.workspace.map", 1, 50).unwrap().unwrap();
        assert_eq!(v["className"], "Folder");
        assert_eq!(v["children"].as_array().unwrap().len(), 2);
        let (_, svc) = store.map_inspect(&pk, "game.workspace", 0, 50).unwrap().unwrap();
        assert_eq!(svc["type"], "service");
        assert!(store.map_inspect(&pk, "game.workspace.nope", 1, 50).unwrap().is_none());

        let (n, items) = store.map_nearby(&pk, (10.0, 5.0, 10.0), 5.0, "", 10).unwrap();
        assert_eq!(n, 2);
        assert_eq!(items[0]["name"], "Gate");

        let (total, counts, samples) = store.map_class_stats(&pk, "", &["Model", "Part"]).unwrap();
        assert_eq!(total, 3);
        assert!(counts.iter().any(|(c, n)| c == "Part" && *n == 1));
        assert_eq!(samples.len(), 2);
    }

    #[test]
    fn shallow_rescan_keeps_deeper_cached_nodes() {
        let store = AppStore::open_in_memory().unwrap();
        let chat = chat_with_game(&store);
        let pk = store.place_key_of_chat(&chat.id).unwrap().unwrap();
        store.ingest_snapshot(&chat.id, &snap(1, true), 3, 300).unwrap();

        // สแกนตื้น: Map ถูกตัด (truncated, ไม่มี children) → ของที่เคยเก็บใต้ Map ต้องยังอยู่
        let shallow = json!({
            "services": [{ "name": "Workspace", "path": "game.Workspace", "accessible": true, "children": [
                { "name": "Map", "path": "game.Workspace.Map", "className": "Folder",
                  "childCount": 2, "truncated": true, "properties": {} } ] }],
            "stats": { "totalNodes": 1, "accessibleServices": 1, "inaccessibleServices": 0, "truncated": false }
        });
        let out = store.ingest_snapshot(&chat.id, &shallow, 1, 50).unwrap();
        assert_eq!(out.index.unwrap().removed, 0);
        assert_eq!(store.map_search(&pk, "chest", "", "", 10).unwrap().0, 1);
    }

    #[test]
    fn reuse_scan_respects_ttl_and_coverage_and_seeds_other_chats() {
        let store = AppStore::open_in_memory().unwrap();
        let a = chat_with_game(&store);
        assert!(store.try_reuse_scan(&a.id, 3, 300, 300).unwrap().is_none()); // ยังไม่เคยสแกน
        store.ingest_snapshot(&a.id, &snap(1, false), 3, 300).unwrap();

        let r = store.try_reuse_scan(&a.id, 3, 300, 300).unwrap().unwrap();
        assert!(!r.seeded);
        assert!(store.try_reuse_scan(&a.id, 3, 300, 0).unwrap().is_none()); // ปิดแคช
        assert!(store.try_reuse_scan(&a.id, 5, 300, 300).unwrap().is_none()); // ขอลึกกว่าที่เคยสแกน

        // แชทใหม่ของแมพเดียวกัน → ได้ snapshot คัดลอกมา ไม่ต้องสแกน
        let b = chat_with_game(&store);
        let r = store.try_reuse_scan(&b.id, 3, 300, 300).unwrap().unwrap();
        assert!(r.seeded);
        let (_, snapshot) = store.get_chat(&b.id).unwrap().unwrap();
        assert!(snapshot.is_some());
    }
    #[test]
    fn script_store_upsert_dedupes_and_prunes_old_runs() {
        let store = AppStore::open_in_memory().unwrap();
        let a = json!([
            { "path": "game.ServerScriptService.Main", "name": "Main", "className": "Script", "source": "print(1)" },
            { "path": "game.ReplicatedStorage.Util", "name": "Util", "className": "ModuleScript", "source": "return {}" },
        ]);
        let o = store.scripts_upsert("place:1", a.as_array().unwrap(), "r1", true).unwrap();
        assert_eq!((o.added, o.total), (2, 2));

        // รอบสอง: Main แก้ไข, Util เหมือนเดิม, ไม่มีตัวอื่น
        let b = json!([
            { "path": "game.ServerScriptService.Main", "name": "Main", "className": "Script", "source": "print(2)" },
            { "path": "game.ReplicatedStorage.Util", "name": "Util", "className": "ModuleScript", "source": "return {}" },
        ]);
        let o = store.scripts_upsert("place:1", b.as_array().unwrap(), "r2", true).unwrap();
        assert_eq!((o.updated, o.unchanged, o.removed), (1, 1, 0));

        // รอบสาม: เหลือตัวเดียว → อีกตัวถูกลบ
        let c = json!([{ "path": "game.ReplicatedStorage.Util", "name": "Util", "className": "ModuleScript", "source": "return {}" }]);
        let o = store.scripts_upsert("place:1", c.as_array().unwrap(), "r3", true).unwrap();
        assert_eq!((o.removed, o.total), (1, 1));
        let got = store.scripts_get("place:1", "GAME.replicatedstorage.util").unwrap().unwrap();
        assert_eq!(got["source"], "return {}");
        assert_eq!(store.scripts_list("place:1", "util").unwrap().len(), 1);
    }

    #[test]
    fn script_store_keeps_versions_and_origins_apart() {
        let store = AppStore::open_in_memory().unwrap();
        // สคริปต์ที่ AI เขียน: แก้ 2 ครั้ง → 2 เวอร์ชัน, ส่งซ้ำเนื้อหาเดิมไม่เพิ่ม
        let (st, v) = store.script_save("place:1", "ai.Door", "Door", "Script", "print('a')", "ai").unwrap();
        assert_eq!((st, v), ("added", 1));
        let (st, v) = store.script_save("place:1", "ai.Door", "Door", "Script", "print('b')", "ai").unwrap();
        assert_eq!((st, v), ("updated", 2));
        let (st, v) = store.script_save("place:1", "ai.Door", "Door", "Script", "print('b')", "ai").unwrap();
        assert_eq!((st, v), ("unchanged", 2));
        let vs = store.script_versions("place:1", "ai.door").unwrap();
        assert_eq!(vs.len(), 2);
        assert_eq!(vs[0]["version"], 2);
        let old = store.script_version_get("place:1", "ai.Door", 1).unwrap().unwrap();
        assert_eq!(old["source"], "print('a')");

        // รอบ Studio ที่ไม่มีสคริปต์ของ AI ต้องไม่ลบสคริปต์ที่ AI เขียน
        let studio = json!([{ "path": "game.Workspace.S", "name": "S", "className": "Script", "source": "x" }]);
        store.scripts_upsert("place:1", studio.as_array().unwrap(), "run1", true).unwrap();
        let o = store.scripts_upsert("place:1", &[], "run2", true).unwrap();
        assert_eq!(o.removed, 1);
        assert!(store.scripts_get("place:1", "ai.door").unwrap().is_some());

        assert!(store.script_delete("place:1", "ai.Door").unwrap());
        assert!(store.script_versions("place:1", "ai.Door").unwrap().is_empty());
    }
}
