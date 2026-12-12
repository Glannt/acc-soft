//! CR-027: moves the grouping that used to live in the Excel file
//! declaration ("Nhóm theo", "Giá trị của nhóm", order table, computed
//! columns, column groups) and in criteria sets ("Xét theo đơn", "ít nhất
//! một dòng") into "Gom nhóm" steps on the diagram.
//!
//! Runs on every open and changes nothing once the data is migrated. Each
//! stored definition and workflow is rewritten in place with its hash
//! recomputed, so the meaning is kept:
//! - a reconcile side that summed by key with "giá trị của nhóm" columns, or
//!   read the order table, now reads a "Gom nhóm" step;
//! - a check whose set was evaluated per group now reads a "Gom nhóm" step;
//!   "ít nhất một dòng" of a text test becomes the test on the joined text;
//! - everything else only loses the old fields (a line check is unchanged).
//!
//! A shape it cannot carry over with the same meaning (e.g. "mọi dòng") stops
//! the migration with `GROUPING_MIGRATION_UNSUPPORTED`: nothing is changed.

use std::collections::{BTreeMap, BTreeSet};

use rusqlite::{Connection, params};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};

fn sha256(text: &str) -> String {
    use std::fmt::Write;
    Sha256::digest(text.as_bytes())
        .iter()
        .fold(String::with_capacity(64), |mut hex, byte| {
            let _ = write!(hex, "{byte:02x}");
            hex
        })
}

/// Why the migration stopped.
#[derive(Debug)]
pub enum MigrationError {
    Unsupported(String),
    Sqlite(rusqlite::Error),
    Json(serde_json::Error),
}

impl std::fmt::Display for MigrationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unsupported(what) => write!(f, "GROUPING_MIGRATION_UNSUPPORTED: {what}"),
            Self::Sqlite(error) => write!(f, "{error}"),
            Self::Json(error) => write!(f, "{error}"),
        }
    }
}

impl std::error::Error for MigrationError {}

impl From<rusqlite::Error> for MigrationError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Sqlite(error)
    }
}

impl From<serde_json::Error> for MigrationError {
    fn from(error: serde_json::Error) -> Self {
        Self::Json(error)
    }
}

type Defs = BTreeMap<(String, String, i64), Value>;

/// How many rows were rewritten.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Migrated {
    pub definitions: usize,
    pub workflows: usize,
}

/// Migrates every stored definition and workflow (one transaction).
///
/// # Errors
///
/// A database error, or a stored shape that cannot be carried over.
pub fn migrate(conn: &Connection) -> Result<Migrated, MigrationError> {
    let tx = conn.unchecked_transaction()?;
    let mut defs: Defs = BTreeMap::new();
    {
        let mut stmt =
            tx.prepare("SELECT kind, def_key, version, definition_json FROM config_definition")?;
        let rows = stmt.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, i64>(2)?,
                row.get::<_, String>(3)?,
            ))
        })?;
        for row in rows {
            let (kind, key, version, text) = row?;
            defs.insert((kind, key, version), serde_json::from_str(&text)?);
        }
    }
    let mut done = Migrated::default();
    // Workflows first: they read the old fields of the definitions.
    for table in ["workflow_version", "workflow_draft"] {
        let (id_col, version_col) = if table == "workflow_version" {
            ("workflow_id", "version")
        } else {
            ("workflow_id", "base_version")
        };
        let mut rows = Vec::new();
        {
            let mut stmt = tx.prepare(&format!(
                "SELECT {id_col}, {version_col}, definition_json FROM {table}"
            ))?;
            let mapped = stmt.query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, String>(2)?,
                ))
            })?;
            for row in mapped {
                rows.push(row?);
            }
        }
        for (id, version, text) in rows {
            let mut workflow: Value = serde_json::from_str(&text)?;
            if migrate_workflow(&mut workflow, &defs)? {
                let text = workflow.to_string();
                if table == "workflow_version" {
                    tx.execute(
                        "UPDATE workflow_version SET definition_json = ?3, sha256 = ?4
                         WHERE workflow_id = ?1 AND version = ?2",
                        params![id, version, text, sha256(&text)],
                    )?;
                } else {
                    tx.execute(
                        "UPDATE workflow_draft SET definition_json = ?3
                         WHERE workflow_id = ?1 AND base_version = ?2",
                        params![id, version, text],
                    )?;
                }
                done.workflows += 1;
            }
        }
    }
    for ((kind, key, version), definition) in &defs {
        let mut definition = definition.clone();
        let changed = match kind.as_str() {
            "SOURCE_SCHEMA" => strip_schema(&mut definition),
            "RECONCILE_SET" => strip(&mut definition, &["left_table", "right_table"]),
            "CRITERIA_SET" => strip_criteria(&mut definition, key)?,
            _ => false,
        };
        if changed {
            let text = definition.to_string();
            tx.execute(
                "UPDATE config_definition SET definition_json = ?4, sha256 = ?5
                 WHERE kind = ?1 AND def_key = ?2 AND version = ?3",
                params![kind, key, version, text, sha256(&text)],
            )?;
            done.definitions += 1;
        }
    }
    tx.commit()?;
    Ok(done)
}

fn strip(value: &mut Value, keys: &[&str]) -> bool {
    let Some(object) = value.as_object_mut() else {
        return false;
    };
    let mut changed = false;
    for key in keys {
        changed |= object.remove(*key).is_some();
    }
    changed
}

fn strip_schema(schema: &mut Value) -> bool {
    let mut changed = strip(schema, &["group_key", "computed_columns", "column_groups"]);
    if let Some(columns) = schema.get_mut("columns").and_then(Value::as_array_mut) {
        for column in columns {
            changed |= strip(column, &["group_value"]);
        }
    }
    changed
}

/// Drops the grain, the table and every quantifier. A set that was
/// evaluated per group is read on the grouped table: "ít nhất một dòng" is
/// kept only where the joined text means the same.
fn strip_criteria(set: &mut Value, key: &str) -> Result<bool, MigrationError> {
    let grouped = per_group(set);
    let mut changed = strip(set, &["grain", "table"]);
    let unsupported =
        |what: &str| MigrationError::Unsupported(format!("Bộ tiêu chí “{key}”: {what}"));
    let tests: BTreeMap<String, String> = set["criteria"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|c| {
            Some((
                c["id"].as_str()?.to_string(),
                c["test"]["op"].as_str().unwrap_or("").to_string(),
            ))
        })
        .collect();
    let check = |criterion: &str, quantifier: &Value| -> Result<(), MigrationError> {
        match quantifier.as_str() {
            None => Ok(()),
            Some("ANY_LINE") if grouped => {
                let op = tests.get(criterion).map_or("", String::as_str);
                // On the joined text of the lines these read the same.
                if ["CONTAINS_KEYWORD", "CONTAINS"].contains(&op) {
                    Ok(())
                } else {
                    Err(unsupported(&format!(
                        "tiêu chí “{criterion}” xét “ít nhất một dòng” với phép thử {op}"
                    )))
                }
            }
            Some(other) => Err(unsupported(&format!(
                "tiêu chí “{criterion}” xét “{other}”"
            ))),
        }
    };
    if let Some(criteria) = set.get_mut("criteria").and_then(Value::as_array_mut) {
        for criterion in criteria {
            if criterion.get("group").is_some() {
                return Err(unsupported("tiêu chí dùng nhóm cột"));
            }
            let id = criterion["id"].as_str().unwrap_or("").to_string();
            if let Some(q) = criterion.get("quantifier") {
                check(&id, q)?;
            }
            changed |= strip(criterion, &["quantifier"]);
        }
    }
    if grouped {
        // An "OPTIONAL" target checks nothing; dropped, so is its criterion.
        if let Some(rules) = set["combination"]["rules"].as_array_mut() {
            for rule in rules {
                for part in ["then", "else"] {
                    if let Some(items) = rule.get_mut(part).and_then(Value::as_array_mut) {
                        let before = items.len();
                        items.retain(|t| t["action"].as_str() != Some("OPTIONAL"));
                        changed |= items.len() != before;
                    }
                }
            }
        }
        // Criteria no rule reads may name columns the grouped table leaves out.
        let used = used_criteria(set);
        if let (Some(used), Some(criteria)) =
            (used, set.get_mut("criteria").and_then(Value::as_array_mut))
        {
            let before = criteria.len();
            criteria.retain(|c| c["id"].as_str().is_some_and(|id| used.contains(id)));
            changed |= criteria.len() != before;
        }
    }
    let combination = &mut set["combination"];
    if let Some(rules) = combination.get_mut("rules").and_then(Value::as_array_mut) {
        for rule in rules {
            changed |= strip(rule, &["scope"]);
            for part in ["when", "then", "else"] {
                if let Some(items) = rule.get_mut(part).and_then(Value::as_array_mut) {
                    for item in items {
                        let id = item["criterion"].as_str().unwrap_or("").to_string();
                        if let Some(q) = item.get("quantifier") {
                            check(&id, q)?;
                        }
                        changed |= strip(item, &["quantifier"]);
                    }
                }
            }
        }
    }
    if let Some(columns) = combination.get_mut("columns").and_then(Value::as_array_mut) {
        for column in columns {
            if column.get("quantifier").is_some() {
                return Err(unsupported("bảng quyết định xét theo nhóm"));
            }
        }
    }
    Ok(changed)
}

/// The set was evaluated per group: grain `GROUP` and, for a "Nếu – thì"
/// set, every enabled rule in `GROUP` scope (a set with rules of both
/// scopes cannot read one table).
fn per_group(set: &Value) -> bool {
    if set["grain"]["kind"].as_str() != Some("GROUP") {
        return false;
    }
    let combination = &set["combination"];
    if combination["kind"].as_str() != Some("CONDITIONAL") {
        return true;
    }
    combination["rules"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|r| r["enabled"].as_bool() != Some(false))
        .any(|r| r["scope"].as_str() == Some("GROUP"))
}

/// The criteria the rules of a "Nếu – thì" set check (an `OPTIONAL` target
/// checks nothing); `None` for another set.
fn used_criteria(set: &Value) -> Option<BTreeSet<String>> {
    let combination = &set["combination"];
    if combination["kind"].as_str() != Some("CONDITIONAL") {
        return None;
    }
    Some(
        combination["rules"]
            .as_array()
            .into_iter()
            .flatten()
            .flat_map(|r| ["when", "then", "else"].map(|p| r[p].clone()))
            .filter_map(|items| items.as_array().cloned())
            .flatten()
            .filter(|i| i["action"].as_str() != Some("OPTIONAL"))
            .filter_map(|i| i["criterion"].as_str().map(str::to_string))
            .collect(),
    )
}

fn has_row_rules(set: &Value) -> bool {
    set["combination"]["rules"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|r| r["enabled"].as_bool() != Some(false))
        .any(|r| r["scope"].as_str() == Some("ROW"))
}

/// The definition a step names: its version, or the newest.
fn definition<'a>(
    defs: &'a Defs,
    kind: &str,
    params: &Value,
    key: &str,
    version: &str,
) -> Option<&'a Value> {
    let key = params[key].as_str()?;
    match params[version].as_i64() {
        Some(v) => defs.get(&(kind.to_string(), key.to_string(), v)),
        None => defs
            .range(
                (kind.to_string(), key.to_string(), i64::MIN)
                    ..=(kind.to_string(), key.to_string(), i64::MAX),
            )
            .next_back()
            .map(|(_, v)| v),
    }
}

/// What a consumer needs of the lines: summed by key with the reconcile
/// (texts must agree), or read as text (a check).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Use {
    Reconcile,
    Check,
}

/// The "Gom nhóm" parameters that read a file of `schema` (old fields) as
/// it was read per group: the columns the step after it reads (`used`)
/// that a "Lọc bảng" before it kept (`kept`).
/// Every column a JSON value names (`"column": "…"`), at any depth.
fn columns_in(value: &Value, out: &mut BTreeSet<String>) {
    match value {
        Value::Object(map) => {
            for (key, item) in map {
                match (key.as_str(), item) {
                    ("column", Value::String(column)) => {
                        out.insert(column.clone());
                    }
                    _ => columns_in(item, out),
                }
            }
        }
        Value::Array(items) => items.iter().for_each(|item| columns_in(item, out)),
        _ => {}
    }
}

fn group_params(
    schema: &Value,
    kept: Option<&BTreeSet<String>>,
    used: &BTreeSet<String>,
    how: Use,
) -> Value {
    let group_key: Vec<String> = schema["group_key"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|k| k.as_str().map(str::to_string))
        .collect();
    let mut once = Vec::new();
    let mut sum = Vec::new();
    let mut join = Vec::new();
    for column in schema["columns"].as_array().into_iter().flatten() {
        let Some(key) = column["key"].as_str() else {
            continue;
        };
        if group_key.iter().any(|k| k == key)
            || kept.is_some_and(|k| !k.contains(key))
            || !used.contains(key)
        {
            continue;
        }
        let text = matches!(column["type"].as_str(), Some("TEXT" | "CODE"));
        if column["group_value"].as_bool() == Some(true) {
            once.push(key);
        } else if matches!(column["type"].as_str(), Some("MONEY" | "QUANTITY")) {
            sum.push(key);
        } else if text && how == Use::Reconcile {
            once.push(key);
        } else if text {
            join.push(key);
        }
    }
    let mut params = Map::new();
    params.insert("group_by".to_string(), json!(group_key));
    for (name, list) in [("once", once), ("sum", sum), ("join", join)] {
        if !list.is_empty() {
            params.insert(name.to_string(), json!(list));
        }
    }
    Value::Object(params)
}

/// Inserts "Gom nhóm" steps where a reconcile or check read per group.
/// `true` when the workflow changed.
#[allow(clippy::too_many_lines)] // one pass over the edges, kept together
fn migrate_workflow(workflow: &mut Value, defs: &Defs) -> Result<bool, MigrationError> {
    let nodes: Vec<Value> = workflow["nodes"].as_array().cloned().unwrap_or_default();
    let node = |id: &str| nodes.iter().find(|n| n["id"].as_str() == Some(id));
    let edges: Vec<Value> = workflow["edges"].as_array().cloned().unwrap_or_default();
    // (from node, params, group step id)
    let mut inserted: Vec<(String, Value, String)> = Vec::new();
    let mut new_nodes = Vec::new();
    let mut new_edges = Vec::new();
    let mut changed = false;
    for edge in &edges {
        let (Some(from), Some(to), Some(port)) = (
            edge["from"]["node"].as_str(),
            edge["to"]["node"].as_str(),
            edge["to"]["port"].as_str(),
        ) else {
            new_edges.push(edge.clone());
            continue;
        };
        let Some(consumer) = node(to) else {
            new_edges.push(edge.clone());
            continue;
        };
        let how = match (consumer["type"].as_str(), port) {
            (Some("reconcile.tables"), "left" | "right") => {
                let Some(set) = definition(
                    defs,
                    "RECONCILE_SET",
                    &consumer["params"],
                    "set",
                    "set_version",
                ) else {
                    new_edges.push(edge.clone());
                    continue;
                };
                let side = if port == "left" { "left" } else { "right" };
                let used = set["comparisons"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .flat_map(|c| c[side].as_array().cloned().unwrap_or_default())
                    .filter_map(|t| t["column"].as_str().map(str::to_string))
                    .collect();
                Some((Use::Reconcile, Some(set.clone()), side, used))
            }
            (Some("check.criteria"), "table") => {
                let Some(set) = definition(
                    defs,
                    "CRITERIA_SET",
                    &consumer["params"],
                    "criteria",
                    "criteria_version",
                ) else {
                    new_edges.push(edge.clone());
                    continue;
                };
                if !per_group(set) {
                    None
                } else if has_row_rules(set) {
                    return Err(MigrationError::Unsupported(format!(
                        "Bước “{to}”: bộ tiêu chí có quy tắc từng dòng và quy tắc theo đơn"
                    )));
                } else {
                    let ids = used_criteria(set);
                    let mut used = BTreeSet::new();
                    for criterion in set["criteria"].as_array().into_iter().flatten() {
                        let id = criterion["id"].as_str().unwrap_or("");
                        if ids.as_ref().is_none_or(|ids| ids.contains(id)) {
                            columns_in(criterion, &mut used);
                        }
                    }
                    Some((Use::Check, None, "table", used))
                }
            }
            _ => None,
        };
        let Some((how, reconcile, side, used)) = how else {
            new_edges.push(edge.clone());
            continue;
        };
        // The file behind the edge, through "Lọc bảng" steps.
        let mut kept: Option<BTreeSet<String>> = None;
        let mut current = from.to_string();
        let source = loop {
            let Some(n) = node(&current) else { break None };
            match n["type"].as_str() {
                Some("source.excel") => break Some(n.clone()),
                Some("table.filter") => {
                    let columns: BTreeSet<String> = n["params"]["columns"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(|c| c.as_str().map(str::to_string))
                        .collect();
                    kept = Some(match kept {
                        Some(k) => k.intersection(&columns).cloned().collect(),
                        None => columns,
                    });
                    let Some(up) = edges
                        .iter()
                        .find(|e| e["to"]["node"].as_str() == Some(&current))
                    else {
                        break None;
                    };
                    current = up["from"]["node"].as_str().unwrap_or("").to_string();
                }
                _ => break None,
            }
        };
        let Some(source) = source else {
            new_edges.push(edge.clone());
            continue;
        };
        let Some(schema) = definition(
            defs,
            "SOURCE_SCHEMA",
            &source["params"],
            "schema",
            "schema_version",
        ) else {
            new_edges.push(edge.clone());
            continue;
        };
        let has_group = schema["group_key"]
            .as_array()
            .is_some_and(|k| !k.is_empty());
        let needed = has_group
            && reconcile
                .as_ref()
                .is_none_or(|set| reconcile_side_needs_group(set, side, schema));
        if !needed {
            new_edges.push(edge.clone());
            continue;
        }
        let params = group_params(schema, kept.as_ref(), &used, how);
        if params["group_by"].as_array().is_some_and(|k| k.len() > 3) {
            return Err(MigrationError::Unsupported(format!(
                "Bước “{to}”: nhóm theo hơn 3 cột"
            )));
        }
        let found = inserted.iter().find(|(f, p, _)| f == from && *p == params);
        let id = if let Some((_, _, id)) = found {
            id.clone()
        } else {
            let index = inserted.iter().filter(|(f, _, _)| f == from).count();
            let mut id = format!("gom_{from}");
            if index > 0 {
                id = format!("{id}_{}", index + 1);
            }
            while nodes.iter().any(|n| n["id"].as_str() == Some(&id)) {
                id.push('_');
            }
            let at = |n: Option<&Value>, axis: &str| {
                n.and_then(|n| n["position"][axis].as_f64()).unwrap_or(0.0)
            };
            let x = f64::midpoint(at(node(from), "x"), at(Some(consumer), "x"));
            let y = f64::midpoint(at(node(from), "y"), at(Some(consumer), "y"))
                + 60.0 * f64::from(u32::try_from(index).unwrap_or(0));
            new_nodes.push(json!({
                "id": id,
                "type": "table.group",
                "params": params.clone(),
                "position": { "x": x.round(), "y": y.round() },
            }));
            new_edges.push(json!({
                "from": { "node": from, "port": edge["from"]["port"] },
                "to": { "node": id, "port": "table" },
            }));
            inserted.push((from.to_string(), params, id.clone()));
            id
        };
        new_edges.push(json!({
            "from": { "node": id, "port": "table" },
            "to": edge["to"],
        }));
        changed = true;
    }
    if changed {
        let mut all = nodes;
        all.extend(new_nodes);
        workflow["nodes"] = Value::Array(all);
        workflow["edges"] = Value::Array(new_edges);
    }
    Ok(changed)
}

/// A reconcile side read the order table, or summed by key with a
/// "giá trị của nhóm" column.
fn reconcile_side_needs_group(set: &Value, side: &str, schema: &Value) -> bool {
    if set[format!("{side}_table")].as_str() == Some("ORDER") {
        return true;
    }
    if set[format!("{side}_aggregation")].as_str() != Some("SUM_BY_KEY") {
        return false;
    }
    let group_values: BTreeSet<&str> = schema["columns"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|c| c["group_value"].as_bool() == Some(true))
        .filter_map(|c| c["key"].as_str())
        .collect();
    set["comparisons"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|c| c[side].as_array().cloned().unwrap_or_default())
        .any(|t| {
            t["column"]
                .as_str()
                .is_some_and(|k| group_values.contains(k))
        })
}
