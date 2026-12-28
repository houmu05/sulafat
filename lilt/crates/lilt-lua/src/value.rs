//! Manual conversion between `serde_json::Value` and mlua values.
//!
//! We deliberately do not use serde's generic serializer here: both
//! directions walk the data explicitly, enforce depth/size limits and reject
//! anything that is not plain nil/bool/number/string/array/string-key map.

use mlua::{Lua, Table, Value};
use serde_json::{Map, Number, Value as Json};
use std::collections::BTreeMap;

/// Limits applied to values crossing the plugin boundary.
#[derive(Clone, Copy, Debug)]
pub(crate) struct DataLimits {
    pub max_depth: usize,
    pub max_table_entries: usize,
}

impl DataLimits {
    pub(crate) fn new(max_depth: usize, max_table_entries: usize) -> Self {
        Self {
            max_depth,
            max_table_entries,
        }
    }
}

fn too_deep(limits: DataLimits) -> String {
    format!(
        "data nesting exceeds {} levels (max {})",
        limits.max_depth, limits.max_depth
    )
}

fn json_to_lua_at(
    lua: &Lua,
    value: &Json,
    limits: DataLimits,
    depth: usize,
) -> Result<Value, String> {
    if depth > limits.max_depth {
        return Err(too_deep(limits));
    }
    match value {
        Json::Null => Ok(Value::Nil),
        Json::Bool(boolean) => Ok(Value::Boolean(*boolean)),
        Json::Number(number) => {
            if let Some(integer) = number.as_i64() {
                Ok(Value::Integer(integer))
            } else if let Some(unsigned) = number.as_u64() {
                // Luau numbers are doubles; values above i64::MAX lose
                // precision just as they would in any JSON-to-double bridge.
                let float = unsigned as f64;
                if float.is_finite() {
                    Ok(Value::Number(float))
                } else {
                    Err("number is not finite".into())
                }
            } else if let Some(float) = number.as_f64() {
                if float.is_finite() {
                    Ok(Value::Number(float))
                } else {
                    Err("number is not finite".into())
                }
            } else {
                Err("unsupported JSON number".into())
            }
        }
        Json::String(text) => lua
            .create_string(text)
            .map(Value::String)
            .map_err(|error| error.to_string()),
        Json::Array(items) => {
            if items.len() > limits.max_table_entries {
                return Err(format!(
                    "table exceeds {} entries",
                    limits.max_table_entries
                ));
            }
            let table = lua.create_table().map_err(|error| error.to_string())?;
            for (index, item) in items.iter().enumerate() {
                let converted = json_to_lua_at(lua, item, limits, depth + 1)?;
                table
                    .raw_set(index + 1, converted)
                    .map_err(|error| error.to_string())?;
            }
            Ok(Value::Table(table))
        }
        Json::Object(entries) => {
            if entries.len() > limits.max_table_entries {
                return Err(format!(
                    "table exceeds {} entries",
                    limits.max_table_entries
                ));
            }
            let table = lua.create_table().map_err(|error| error.to_string())?;
            for (key, item) in entries {
                let converted = json_to_lua_at(lua, item, limits, depth + 1)?;
                table
                    .raw_set(key.as_str(), converted)
                    .map_err(|error| error.to_string())?;
            }
            Ok(Value::Table(table))
        }
    }
}

/// Convert JSON data to a fresh Lua value, enforcing the data limits.
pub(crate) fn json_to_lua(lua: &Lua, value: &Json, limits: DataLimits) -> Result<Value, String> {
    json_to_lua_at(lua, value, limits, 0)
}

fn too_many_entries(limits: DataLimits) -> String {
    format!("table exceeds {} entries", limits.max_table_entries)
}

/// Convert a Lua value to JSON data. Only data values are accepted.
pub(crate) fn lua_to_json(value: Value, limits: DataLimits) -> Result<Json, String> {
    let mut ancestors: Vec<*const std::ffi::c_void> = Vec::new();
    lua_to_json_at(value, limits, 0, &mut ancestors)
}

fn lua_to_json_at(
    value: Value,
    limits: DataLimits,
    depth: usize,
    ancestors: &mut Vec<*const std::ffi::c_void>,
) -> Result<Json, String> {
    if depth > limits.max_depth {
        return Err(too_deep(limits));
    }
    match value {
        Value::Nil => Ok(Json::Null),
        Value::Boolean(boolean) => Ok(Json::Bool(boolean)),
        Value::Integer(integer) => Ok(Json::Number(Number::from(integer))),
        Value::Number(float) => {
            if !float.is_finite() {
                return Err("NaN and infinity cannot cross the plugin boundary".into());
            }
            // Luau represents both integer-looking and fractional numbers as
            // doubles. Normalize integral finite numbers to JSON integers so
            // `1` stays `1` instead of becoming `1.0` on the host side.
            const I64_MIN_AS_F64: f64 = -9_223_372_036_854_775_808.0;
            const I64_UPPER_EXCLUSIVE: f64 = 9_223_372_036_854_775_808.0;
            if float.fract() == 0.0 && (I64_MIN_AS_F64..I64_UPPER_EXCLUSIVE).contains(&float) {
                Ok(Json::Number(Number::from(float as i64)))
            } else {
                Number::from_f64(float)
                    .map(Json::Number)
                    .ok_or_else(|| "number is not finite".to_string())
            }
        }
        Value::String(text) => {
            let bytes = text.as_bytes();
            let utf8 = std::str::from_utf8(&bytes)
                .map_err(|_| "string is not valid UTF-8 and cannot be JSON data".to_string())?;
            Ok(Json::String(utf8.to_owned()))
        }
        Value::Table(table) => {
            let pointer = table.to_pointer();
            if ancestors.contains(&pointer) {
                return Err("cyclic table cannot cross the plugin boundary".into());
            }
            ancestors.push(pointer);
            let result = table_to_json(&table, limits, depth, ancestors);
            ancestors.pop();
            result
        }
        other => Err(format!(
            "Only data can cross the plugin boundary (got {})",
            other.type_name()
        )),
    }
}

fn table_to_json(
    table: &Table,
    limits: DataLimits,
    depth: usize,
    ancestors: &mut Vec<*const std::ffi::c_void>,
) -> Result<Json, String> {
    let mut array_entries: BTreeMap<usize, Json> = BTreeMap::new();
    let mut map_entries = Map::new();
    let mut count = 0usize;
    for pair in table.pairs::<Value, Value>() {
        let (key, item) = pair.map_err(|error| format!("cannot iterate Lua table: {error}"))?;
        count += 1;
        if count > limits.max_table_entries {
            return Err(too_many_entries(limits));
        }
        match key {
            Value::String(text) => {
                if !array_entries.is_empty() {
                    return Err(
                        "table mixes string and integer keys; expected an array or a string-key map"
                            .into(),
                    );
                }
                let bytes = text.as_bytes();
                let key = std::str::from_utf8(&bytes)
                    .map_err(|_| "table key is not valid UTF-8".to_string())?
                    .to_owned();
                map_entries.insert(key, lua_to_json_at(item, limits, depth + 1, ancestors)?);
            }
            Value::Integer(integer) => {
                if !map_entries.is_empty() {
                    return Err(
                        "table mixes string and integer keys; expected an array or a string-key map"
                            .into(),
                    );
                }
                if integer < 1 || integer as u128 > limits.max_table_entries as u128 {
                    return Err(format!(
                        "Invalid table key: integer array key {integer} is outside 1..={}",
                        limits.max_table_entries
                    ));
                }
                array_entries.insert(
                    integer as usize,
                    lua_to_json_at(item, limits, depth + 1, ancestors)?,
                );
            }
            Value::Number(number) => {
                if !map_entries.is_empty() {
                    return Err(
                        "table mixes string and integer keys; expected an array or a string-key map"
                            .into(),
                    );
                }
                if !number.is_finite()
                    || number.fract() != 0.0
                    || number < 1.0
                    || number > limits.max_table_entries as f64
                {
                    return Err("Invalid table key: only string keys and 1..n integer array keys are allowed".into());
                }
                array_entries.insert(
                    number as usize,
                    lua_to_json_at(item, limits, depth + 1, ancestors)?,
                );
            }
            _ => {
                return Err(
                    "Invalid table key: only string keys and 1..n integer array keys are allowed"
                        .into(),
                );
            }
        }
    }

    if array_entries.is_empty() {
        return Ok(Json::Object(map_entries));
    }
    if array_entries.len() != count
        || array_entries
            .keys()
            .enumerate()
            .any(|(position, key)| *key != position + 1)
    {
        return Err("table is not a contiguous 1..n array and is not a string-key map".into());
    }
    let mut items = Vec::with_capacity(array_entries.len());
    for index in 1..=array_entries.len() {
        items.push(array_entries.remove(&index).expect("array keys are 1..n"));
    }
    Ok(Json::Array(items))
}
