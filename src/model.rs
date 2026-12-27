use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Method {
    Get,
    Post,
    Put,
    Patch,
    Delete,
    Head,
    Options,
}

impl Method {
    pub const ALL: [Method; 7] = [
        Method::Get,
        Method::Post,
        Method::Put,
        Method::Patch,
        Method::Delete,
        Method::Head,
        Method::Options,
    ];

    pub fn as_str(&self) -> &'static str {
        match self {
            Method::Get => "GET",
            Method::Post => "POST",
            Method::Put => "PUT",
            Method::Patch => "PATCH",
            Method::Delete => "DELETE",
            Method::Head => "HEAD",
            Method::Options => "OPTIONS",
        }
    }

    pub fn parse(s: &str) -> Option<Method> {
        Method::ALL.into_iter().find(|m| m.as_str().eq_ignore_ascii_case(s))
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KeyValue {
    pub key: String,
    pub value: String,
    pub enabled: bool,
}

impl KeyValue {
    pub fn new(key: impl Into<String>, value: impl Into<String>) -> Self {
        KeyValue { key: key.into(), value: value.into(), enabled: true }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Body {
    None,
    Json(String),
    Form(Vec<KeyValue>),
    Raw { content_type: String, text: String },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Auth {
    None,
    Bearer(String),
    Basic { user: String, pass: String },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Request {
    pub id: String,
    pub name: String,
    pub method: Method,
    pub url: String,
    pub params: Vec<KeyValue>,
    pub headers: Vec<KeyValue>,
    pub body: Body,
    pub auth: Auth,
}

pub fn new_id() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("{:x}{:x}", nanos, COUNTER.fetch_add(1, Ordering::Relaxed))
}

impl Default for Request {
    fn default() -> Self {
        Request {
            id: new_id(),
            name: "Request baru".into(),
            method: Method::Get,
            url: String::new(),
            params: Vec::new(),
            headers: Vec::new(),
            body: Body::None,
            auth: Auth::None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Node {
    Folder { name: String, children: Vec<Node> },
    Request(Request),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Collection {
    pub name: String,
    pub items: Vec<Node>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Environment {
    pub name: String,
    pub vars: Vec<KeyValue>,
}

impl Environment {
    pub fn map(&self) -> HashMap<String, String> {
        self.vars
            .iter()
            .filter(|v| v.enabled && !v.key.is_empty())
            .map(|v| (v.key.clone(), v.value.clone()))
            .collect()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub at_unix: u64,
    pub request: Request,
    pub status: Option<u16>,
    pub elapsed_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct AppState {
    pub active_env: Option<String>,
    pub open_request: Option<String>,
    /// Unsaved editor contents at exit, restored on next launch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub draft: Option<Request>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timeout_secs: Option<u64>,
}

/// Index path into a collection tree, e.g. `[1, 0]` = first child of the second top-level item.
pub type NodePath = Vec<usize>;

impl Collection {
    pub fn node(&self, path: &[usize]) -> Option<&Node> {
        let (first, rest) = path.split_first()?;
        let mut cur = self.items.get(*first)?;
        for &i in rest {
            match cur {
                Node::Folder { children, .. } => cur = children.get(i)?,
                Node::Request(_) => return None,
            }
        }
        Some(cur)
    }

    pub fn node_mut(&mut self, path: &[usize]) -> Option<&mut Node> {
        let (first, rest) = path.split_first()?;
        let mut cur = self.items.get_mut(*first)?;
        for &i in rest {
            match cur {
                Node::Folder { children, .. } => cur = children.get_mut(i)?,
                Node::Request(_) => return None,
            }
        }
        Some(cur)
    }

    /// Children list at `folder` (`[]` = top level); `None` if the path is not a folder.
    fn children_mut(&mut self, folder: &[usize]) -> Option<&mut Vec<Node>> {
        if folder.is_empty() {
            return Some(&mut self.items);
        }
        match self.node_mut(folder)? {
            Node::Folder { children, .. } => Some(children),
            Node::Request(_) => None,
        }
    }

    pub fn find_request(&self, id: &str) -> Option<NodePath> {
        fn walk(nodes: &[Node], id: &str, path: &mut Vec<usize>) -> bool {
            for (i, n) in nodes.iter().enumerate() {
                path.push(i);
                match n {
                    Node::Request(r) if r.id == id => return true,
                    Node::Folder { children, .. } if walk(children, id, path) => return true,
                    _ => {}
                }
                path.pop();
            }
            false
        }
        let mut path = Vec::new();
        walk(&self.items, id, &mut path).then_some(path)
    }

    /// Appends `node` to the folder at `folder` (`[]` = top level) and returns its path.
    pub fn insert(&mut self, folder: &[usize], node: Node) -> Option<NodePath> {
        let children = self.children_mut(folder)?;
        children.push(node);
        let mut path = folder.to_vec();
        path.push(children.len() - 1);
        Some(path)
    }

    pub fn remove(&mut self, path: &[usize]) -> Option<Node> {
        let (last, parent) = path.split_last()?;
        let children = self.children_mut(parent)?;
        (*last < children.len()).then(|| children.remove(*last))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree() -> Collection {
        let r = |id: &str| Node::Request(Request { id: id.into(), ..Request::default() });
        Collection {
            name: "C".into(),
            items: vec![r("a"), Node::Folder { name: "F".into(), children: vec![r("b"), r("c")] }],
        }
    }

    #[test]
    fn find_and_get_request() {
        let c = tree();
        assert_eq!(c.find_request("c"), Some(vec![1, 1]));
        assert_eq!(c.find_request("zz"), None);
        assert!(matches!(c.node(&[1, 0]), Some(Node::Request(r)) if r.id == "b"));
        assert!(c.node(&[5]).is_none());
        assert!(c.node(&[0, 0]).is_none());
    }

    #[test]
    fn insert_and_remove() {
        let mut c = tree();
        let p = c.insert(&[1], Node::Request(Request { id: "d".into(), ..Request::default() })).unwrap();
        assert_eq!(p, vec![1, 2]);
        let p = c.insert(&[], Node::Folder { name: "G".into(), children: vec![] }).unwrap();
        assert_eq!(p, vec![2]);
        assert!(c.insert(&[0], Node::Folder { name: "x".into(), children: vec![] }).is_none());
        assert!(matches!(c.remove(&[1, 0]), Some(Node::Request(r)) if r.id == "b"));
        assert_eq!(c.find_request("c"), Some(vec![1, 0]));
        assert!(c.remove(&[9]).is_none());
    }

    #[test]
    fn collection_roundtrip() {
        let req = Request {
            name: "Create".into(),
            method: Method::Post,
            url: "{{base}}/users".into(),
            body: Body::Json("{\"a\":1}".into()),
            auth: Auth::Bearer("{{token}}".into()),
            ..Request::default()
        };
        let c = Collection {
            name: "Demo".into(),
            items: vec![Node::Folder { name: "Users".into(), children: vec![Node::Request(req)] }],
        };
        let s = serde_json::to_string(&c).unwrap();
        let back: Collection = serde_json::from_str(&s).unwrap();
        assert_eq!(back, c);
    }

    #[test]
    fn env_map_skips_disabled() {
        let env = Environment {
            name: "dev".into(),
            vars: vec![
                KeyValue { key: "a".into(), value: "1".into(), enabled: true },
                KeyValue { key: "b".into(), value: "2".into(), enabled: false },
            ],
        };
        let m = env.map();
        assert_eq!(m.len(), 1);
        assert_eq!(m.get("a").map(String::as_str), Some("1"));
    }
}
