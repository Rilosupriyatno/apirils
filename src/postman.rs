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

/// Postman v2.1 stores auth params as `[{key, value}, ...]`; v2.0 as `{key: value}`.
fn auth_param(auth: &Value, kind: &str, key: &str) -> String {
    match &auth[kind] {
        Value::Array(rows) => rows.iter().find(|r| r["key"] == key).map(|r| s(&r["value"])).unwrap_or_default(),
        obj => s(&obj[key]),
    }
}

/// Replaces each `:name` path segment with its value. Variables without a value stay
/// literal and are reported.
fn substitute_path_vars(url: &str, vars: &[KeyValue], req_name: &str, warnings: &mut Vec<String>) -> String {
    let mut out = url.to_string();
    for v in vars.iter().filter(|v| !v.key.is_empty()) {
        let pat = format!(":{}", v.key);
        if v.value.is_empty() {
            warnings.push(format!("{req_name}: path variable {pat} tanpa nilai, isi manual"));
            continue;
        }
        let mut result = String::new();
        let mut rest = out.as_str();
        while let Some(i) = rest.find(&pat) {
            let after = &rest[i + pat.len()..];
            let boundary = after.is_empty() || after.starts_with(['/', '?', '#']);
            let starts_segment = rest[..i].ends_with('/');
            result.push_str(&rest[..i]);
            result.push_str(if boundary && starts_segment { &v.value } else { &pat });
            rest = after;
        }
        result.push_str(rest);
        out = result;
    }
    out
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
        u => {
            let path_vars = key_values(u.get("variable"));
            // Postman leaves disabled query rows out of `raw`; keep them as disabled params.
            req.params = key_values(u.get("query")).into_iter().filter(|q| !q.enabled).collect();
            substitute_path_vars(&s(&u["raw"]), &path_vars, name, warnings)
        }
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
            if item["auth"]["type"].as_str().is_some_and(|t| t != "noauth") {
                warnings.push(format!("{name}: auth tingkat folder tidak diimpor, atur di tiap request"));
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

    fn one(item: &str) -> (Request, Vec<String>) {
        let json = format!(
            r#"{{"info":{{"name":"T","schema":"https://schema.getpostman.com/json/collection/v2.1.0/collection.json"}},"item":[{item}]}}"#
        );
        let (c, _, w) = import(&json).unwrap();
        let Node::Request(r) = c.items[0].clone() else { panic!() };
        (r, w)
    }

    #[test]
    fn path_variables_are_substituted() {
        let (r, w) = one(r#"{"name":"Get","request":{"method":"GET","url":{"raw":"{{base}}/users/:id/posts/:pid","variable":[{"key":"id","value":"42"},{"key":"pid","value":""}]}}}"#);
        assert_eq!(r.url, "{{base}}/users/42/posts/:pid");
        assert!(w.iter().any(|w| w.contains(":pid")), "{w:?}");
    }

    #[test]
    fn disabled_query_params_are_kept_disabled() {
        let (r, _) = one(r#"{"name":"Q","request":{"method":"GET","url":{"raw":"h/x?a=1","query":[{"key":"a","value":"1"},{"key":"debug","value":"true","disabled":true}]}}}"#);
        assert_eq!(r.url, "h/x?a=1");
        assert_eq!(r.params.len(), 1);
        assert_eq!(r.params[0].key, "debug");
        assert!(!r.params[0].enabled);
    }

    #[test]
    fn v20_object_style_auth() {
        let (r, _) = one(r#"{"name":"A","request":{"method":"GET","url":"h","auth":{"type":"bearer","bearer":{"token":"tok"}}}}"#);
        assert_eq!(r.auth, Auth::Bearer("tok".into()));
        let (r, _) = one(r#"{"name":"B","request":{"method":"GET","url":"h","auth":{"type":"basic","basic":{"username":"u","password":"p"}}}}"#);
        assert_eq!(r.auth, Auth::Basic { user: "u".into(), pass: "p".into() });
    }

    #[test]
    fn folder_auth_is_warned() {
        let json = r#"{"info":{"name":"T","schema":"https://schema.getpostman.com/json/collection/v2.1.0/collection.json"},
            "item":[{"name":"F","auth":{"type":"bearer","bearer":[{"key":"token","value":"x"}]},"item":[]}]}"#;
        let (_, _, w) = import(json).unwrap();
        assert!(w.iter().any(|w| w.contains("F") && w.contains("auth")), "{w:?}");
    }

    #[test]
    fn rejects_non_postman() {
        assert!(import("{}").is_err());
        assert!(import("not json").is_err());
    }
}
