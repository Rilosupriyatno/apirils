use crate::model::*;
use serde_json::Value;

fn s(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

fn key_values(v: Option<&Value>) -> Vec<KeyValue> {
    v.and_then(Value::as_array)
        .map(|rows| {
            rows.iter()
                .map(|r| KeyValue {
                    key: s(&r["key"]),
                    value: s(&r["value"]),
                    enabled: !r["disabled"].as_bool().unwrap_or(false),
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Postman stores auth params as `[{key, value}, ...]`.
fn auth_param(auth: &Value, kind: &str, key: &str) -> String {
    auth[kind]
        .as_array()
        .and_then(|rows| rows.iter().find(|r| r["key"] == key))
        .map(|r| s(&r["value"]))
        .unwrap_or_default()
}

fn convert_request(name: &str, item: &Value, warnings: &mut Vec<String>) -> Request {
    let mut req = Request { name: name.to_string(), ..Request::default() };
    let r = &item["request"];
    if let Value::String(url) = r {
        req.url = url.clone();
        return req;
    }
    let method = r["method"].as_str().unwrap_or("GET");
    req.method = Method::parse(method).unwrap_or_else(|| {
        warnings.push(format!("{name}: method {method} tidak didukung, diganti GET"));
        Method::Get
    });
    req.url = match &r["url"] {
        Value::String(u) => u.clone(),
        u => s(&u["raw"]),
    };
    req.headers = key_values(r.get("header"));

    let body = &r["body"];
    req.body = match body["mode"].as_str() {
        None => Body::None,
        Some("raw") => {
            let text = s(&body["raw"]);
            if body["options"]["raw"]["language"] == "json" {
                Body::Json(text)
            } else {
                Body::Raw { content_type: "text/plain".into(), text }
            }
        }
        Some("urlencoded") => Body::Form(key_values(body.get("urlencoded"))),
        Some(other) => {
            warnings.push(format!("{name}: body {other} tidak didukung, dilewati"));
            Body::None
        }
    };

    let auth = &r["auth"];
    req.auth = match auth["type"].as_str() {
        None | Some("noauth") => Auth::None,
        Some("bearer") => Auth::Bearer(auth_param(auth, "bearer", "token")),
        Some("basic") => Auth::Basic {
            user: auth_param(auth, "basic", "username"),
            pass: auth_param(auth, "basic", "password"),
        },
        Some(other) => {
            warnings.push(format!("{name}: auth {other} tidak didukung, dilewati"));
            Auth::None
        }
    };
    req
}

fn convert_items(items: &Value, warnings: &mut Vec<String>) -> Vec<Node> {
    let Some(items) = items.as_array() else { return Vec::new() };
    items
        .iter()
        .map(|item| {
            let name = item["name"].as_str().unwrap_or("Tanpa nama").to_string();
            if item.get("event").and_then(Value::as_array).is_some_and(|e| !e.is_empty()) {
                warnings.push(format!("{name}: script (pre-request/test) tidak didukung, dilewati"));
            }
            if item.get("item").is_some() {
                Node::Folder { children: convert_items(&item["item"], warnings), name }
            } else {
                Node::Request(convert_request(&name, item, warnings))
            }
        })
        .collect()
}

/// Imports a Postman v2.0/v2.1 collection. Unsupported features become warnings.
pub fn import(json: &str) -> Result<(Collection, Option<Environment>, Vec<String>), String> {
    let root: Value = serde_json::from_str(json).map_err(|e| format!("Bukan JSON valid: {e}"))?;
    let schema = root["info"]["schema"].as_str().unwrap_or("");
    if !schema.contains("collection/v2") {
        return Err("Bukan koleksi Postman v2.x (info.schema tidak dikenali)".into());
    }
    let name = root["info"]["name"].as_str().unwrap_or("Koleksi Postman").to_string();
    let mut warnings = Vec::new();
    if root.get("event").and_then(Value::as_array).is_some_and(|e| !e.is_empty()) {
        warnings.push(format!("{name}: script koleksi tidak didukung, dilewati"));
    }
    if root["auth"]["type"].as_str().is_some_and(|t| t != "noauth") {
        warnings.push(format!("{name}: auth tingkat koleksi tidak diimpor, atur di tiap request"));
    }
    let items = convert_items(&root["item"], &mut warnings);
    let vars = key_values(root.get("variable"));
    let env = (!vars.is_empty()).then(|| Environment { name: format!("{name} vars"), vars });
    Ok((Collection { name, items }, env, warnings))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn requests(c: &Collection) -> Vec<&Request> {
        let Node::Folder { children, .. } = &c.items[0] else { panic!("expected folder") };
        children.iter().map(|n| match n {
            Node::Request(r) => r,
            _ => panic!("expected request"),
        }).collect()
    }

    #[test]
    fn imports_fixture() {
        let json = include_str!("../tests/fixtures/postman_v21.json");
        let (c, env, warnings) = import(json).unwrap();
        assert_eq!(c.name, "Demo");
        let Node::Folder { name, .. } = &c.items[0] else { panic!() };
        assert_eq!(name, "Users");
        let rs = requests(&c);
        assert_eq!(rs.len(), 4);
        assert_eq!(rs[0].url, "{{base}}/users");
        assert_eq!(rs[0].method, Method::Get);
        assert_eq!(rs[0].headers[0].key, "X-Debug");
        assert!(!rs[0].headers[0].enabled);
        assert_eq!(rs[1].method, Method::Post);
        assert_eq!(rs[1].body, Body::Json("{\"name\":\"a\"}".into()));
        assert_eq!(rs[1].auth, Auth::Bearer("{{token}}".into()));
        assert_eq!(rs[3].url, "{{base}}/ping");
        let env = env.unwrap();
        assert_eq!(env.name, "Demo vars");
        let keys: Vec<_> = env.vars.iter().map(|v| v.key.as_str()).collect();
        assert_eq!(keys, vec!["base", "token"]);
        assert!(warnings.len() >= 2, "{warnings:?}");
        assert!(warnings.iter().any(|w| w.contains("formdata")));
        assert!(warnings.iter().any(|w| w.contains("script")));
    }

    #[test]
    fn rejects_non_postman() {
        assert!(import("{}").is_err());
        assert!(import("not json").is_err());
    }
}
