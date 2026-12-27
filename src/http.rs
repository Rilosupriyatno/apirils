use crate::interpolate::interpolate;
use crate::model::*;
use std::collections::HashMap;
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// Response bodies larger than this are shown truncated (saving still writes the full body).
pub const MAX_DISPLAY: usize = 5 * 1024 * 1024;
pub const DEFAULT_TIMEOUT_SECS: u64 = 30;

#[derive(Debug)]
pub struct Response {
    pub status: u16,
    pub reason: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
    pub elapsed_ms: u64,
}

#[derive(Debug)]
pub enum DisplayBody {
    Json(serde_json::Value),
    Text { text: String, truncated: bool },
    Binary(usize),
}

impl Response {
    pub fn size(&self) -> usize {
        self.body.len()
    }

    pub fn display(&self) -> DisplayBody {
        if self.body.len() <= MAX_DISPLAY
            && let Ok(v) = serde_json::from_slice::<serde_json::Value>(&self.body)
            && (v.is_object() || v.is_array())
        {
            return DisplayBody::Json(v);
        }
        let truncated = self.body.len() > MAX_DISPLAY;
        let slice = &self.body[..self.body.len().min(MAX_DISPLAY)];
        let text = match std::str::from_utf8(slice) {
            Ok(t) => t,
            // A truncation cut inside a multi-byte char is fine; anything else is binary.
            Err(e) if truncated && e.error_len().is_none() => {
                std::str::from_utf8(&slice[..e.valid_up_to()]).unwrap_or_default()
            }
            Err(_) => return DisplayBody::Binary(self.body.len()),
        };
        DisplayBody::Text { text: text.to_string(), truncated }
    }
}

/// Full error text including causes (reqwest's top-level message alone is often just "builder error").
fn error_chain(e: &dyn std::error::Error) -> String {
    let mut msg = e.to_string();
    let mut src = e.source();
    while let Some(s) = src {
        msg.push_str(": ");
        msg.push_str(&s.to_string());
        src = s.source();
    }
    msg
}

pub fn client(timeout: Duration) -> reqwest::blocking::Client {
    reqwest::blocking::Client::builder()
        .timeout(timeout)
        .user_agent(concat!("apirils/", env!("CARGO_PKG_VERSION")))
        .build()
        .expect("TLS backend available")
}

fn enabled<'a>(rows: &'a [KeyValue], vars: &'a HashMap<String, String>) -> impl Iterator<Item = (String, String)> + 'a {
    rows.iter()
        .filter(|kv| kv.enabled && !kv.key.trim().is_empty())
        .map(|kv| (interpolate(kv.key.trim(), vars), interpolate(&kv.value, vars)))
}

/// Resolves `{{vars}}` and turns a saved request into a ready-to-send reqwest request.
/// True if `url` starts with `scheme://`. Only the part before the first `/`, `?` or `#`
/// counts, so a URL inside the query (`?next=https://…`) is not mistaken for the scheme.
fn has_scheme(url: &str) -> bool {
    let head = &url[..url.find(['/', '?', '#']).unwrap_or(url.len())];
    head.ends_with(':') && url[head.len()..].starts_with("//")
}

pub fn build(
    client: &reqwest::blocking::Client,
    req: &Request,
    vars: &HashMap<String, String>,
) -> Result<reqwest::blocking::Request, String> {
    let raw = interpolate(req.url.trim(), vars);
    let with_scheme = if has_scheme(&raw) { raw } else { format!("http://{raw}") };
    let mut url = reqwest::Url::parse(&with_scheme).map_err(|e| format!("URL tidak valid: {e}"))?;
    let params: Vec<_> = enabled(&req.params, vars).collect();
    if !params.is_empty() {
        url.query_pairs_mut().extend_pairs(params);
    }
    let method = reqwest::Method::from_bytes(req.method.as_str().as_bytes()).map_err(|e| e.to_string())?;

    let headers: Vec<_> = enabled(&req.headers, vars).collect();
    let has_content_type = headers.iter().any(|(k, _)| k.eq_ignore_ascii_case("content-type"));
    let mut b = client.request(method, url);
    // A set Auth tab wins over a hand-written Authorization header (never send both).
    let skip_auth_header = req.auth != Auth::None;
    for (k, v) in &headers {
        if skip_auth_header && k.eq_ignore_ascii_case("authorization") {
            continue;
        }
        b = b.header(k.as_str(), v.as_str());
    }
    b = match &req.auth {
        Auth::None => b,
        Auth::Bearer(t) => b.bearer_auth(interpolate(t, vars)),
        Auth::Basic { user, pass } => b.basic_auth(interpolate(user, vars), Some(interpolate(pass, vars))),
    };
    let default_type = |b: reqwest::blocking::RequestBuilder, ct: &str| {
        if has_content_type || ct.is_empty() { b } else { b.header("content-type", ct) }
    };
    b = match &req.body {
        Body::None => b,
        Body::Json(text) => default_type(b, "application/json").body(interpolate(text, vars)),
        Body::Raw { content_type, text } => default_type(b, content_type).body(interpolate(text, vars)),
        Body::Form(rows) => {
            let pairs: Vec<_> = enabled(rows, vars).collect();
            let encoded = reqwest::Url::parse_with_params("x:", &pairs).map_err(|e| e.to_string())?;
            default_type(b, "application/x-www-form-urlencoded").body(encoded.query().unwrap_or("").to_string())
        }
    };
    b.build().map_err(|e| error_chain(&e))
}

/// Sends synchronously and reads the whole body.
pub fn send(
    client: &reqwest::blocking::Client,
    req: &Request,
    vars: &HashMap<String, String>,
) -> Result<Response, String> {
    let built = build(client, req, vars)?;
    let start = Instant::now();
    let resp = client.execute(built).map_err(|e| error_chain(&e))?;
    let status = resp.status();
    let headers = resp
        .headers()
        .iter()
        .map(|(k, v)| (k.to_string(), String::from_utf8_lossy(v.as_bytes()).into_owned()))
        .collect();
    let body = resp.bytes().map_err(|e| error_chain(&e))?.to_vec();
    Ok(Response {
        status: status.as_u16(),
        reason: status.canonical_reason().unwrap_or("").to_string(),
        headers,
        body,
        elapsed_ms: start.elapsed().as_millis() as u64,
    })
}

pub type SendResult = (u64, Result<Response, String>);

/// Sends on a worker thread; the result comes back on `tx` tagged with `ticket`.
/// Cancelling is done by the UI bumping its ticket and ignoring stale results.
pub fn spawn_send(
    req: Request,
    vars: HashMap<String, String>,
    timeout: Duration,
    ticket: u64,
    tx: mpsc::Sender<SendResult>,
    ctx: eframe::egui::Context,
) {
    std::thread::spawn(move || {
        let result = send(&client(timeout), &req, &vars);
        let _ = tx.send((ticket, result));
        ctx.request_repaint();
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    fn no_vars() -> HashMap<String, String> {
        HashMap::new()
    }

    fn req(url: &str) -> Request {
        Request { url: url.into(), ..Request::default() }
    }

    fn header<'a>(r: &'a reqwest::blocking::Request, name: &str) -> Vec<&'a str> {
        r.headers().get_all(name).iter().map(|v| v.to_str().unwrap()).collect()
    }

    #[test]
    fn auth_tab_replaces_manual_authorization_header() {
        let mut r = req("http://h/");
        r.headers.push(KeyValue::new("Authorization", "Bearer manual"));
        r.auth = Auth::Bearer("tab".into());
        let b = build(&client(Duration::from_secs(1)), &r, &no_vars()).unwrap();
        assert_eq!(header(&b, "authorization"), vec!["Bearer tab"]);
        r.auth = Auth::None;
        let b = build(&client(Duration::from_secs(1)), &r, &no_vars()).unwrap();
        assert_eq!(header(&b, "authorization"), vec!["Bearer manual"]);
    }

    #[test]
    fn adds_http_scheme() {
        let r = build(&client(Duration::from_secs(1)), &req("localhost:9/a"), &no_vars()).unwrap();
        assert_eq!(r.url().as_str(), "http://localhost:9/a");
    }

    #[test]
    fn adds_http_scheme_when_query_contains_a_url() {
        let c = client(Duration::from_secs(1));
        let r = build(&c, &req("localhost:9/x?next=https://a.b/c"), &no_vars()).unwrap();
        assert_eq!(r.url().as_str(), "http://localhost:9/x?next=https://a.b/c");
        let r = build(&c, &req("example.com/cb#u=http://z"), &no_vars()).unwrap();
        assert_eq!(r.url().host_str(), Some("example.com"));
        let r = build(&c, &req("HTTPS://example.com/a"), &no_vars()).unwrap();
        assert_eq!(r.url().scheme(), "https");
    }

    #[test]
    fn invalid_url_is_err() {
        assert!(build(&client(Duration::from_secs(1)), &req("http://"), &no_vars()).is_err());
        assert!(build(&client(Duration::from_secs(1)), &req(""), &no_vars()).is_err());
    }

    #[test]
    fn disabled_rows_skipped() {
        let mut q = req("http://x/");
        q.headers = vec![KeyValue::new("X-A", "1"), KeyValue { enabled: false, ..KeyValue::new("X-B", "2") }];
        q.params = vec![KeyValue { enabled: false, ..KeyValue::new("p", "1") }];
        let r = build(&client(Duration::from_secs(1)), &q, &no_vars()).unwrap();
        assert_eq!(header(&r, "x-a"), vec!["1"]);
        assert!(header(&r, "x-b").is_empty());
        assert_eq!(r.url().query(), None);
    }

    #[test]
    fn json_sets_content_type() {
        let mut q = req("http://x/");
        q.method = Method::Post;
        q.body = Body::Json("{}".into());
        let r = build(&client(Duration::from_secs(1)), &q, &no_vars()).unwrap();
        assert_eq!(header(&r, "content-type"), vec!["application/json"]);
        assert_eq!(r.method().as_str(), "POST");
    }

    #[test]
    fn user_content_type_kept() {
        let mut q = req("http://x/");
        q.headers = vec![KeyValue::new("content-type", "application/vnd.api+json")];
        q.body = Body::Json("{}".into());
        let r = build(&client(Duration::from_secs(1)), &q, &no_vars()).unwrap();
        assert_eq!(header(&r, "content-type"), vec!["application/vnd.api+json"]);
    }

    #[test]
    fn bearer_auth_and_vars() {
        let mut q = req("{{base}}/me");
        q.auth = Auth::Bearer("{{token}}".into());
        let vars: HashMap<String, String> =
            [("base".to_string(), "http://h".to_string()), ("token".to_string(), "abc".to_string())].into();
        let r = build(&client(Duration::from_secs(1)), &q, &vars).unwrap();
        assert_eq!(r.url().as_str(), "http://h/me");
        assert_eq!(header(&r, "authorization"), vec!["Bearer abc"]);
    }

    #[test]
    fn params_appended() {
        let mut q = req("http://x/a?z=1");
        q.params = vec![KeyValue::new("q", "hi there")];
        let r = build(&client(Duration::from_secs(1)), &q, &no_vars()).unwrap();
        assert_eq!(r.url().query(), Some("z=1&q=hi+there"));
    }

    fn resp(body: Vec<u8>) -> Response {
        Response { status: 200, reason: "OK".into(), headers: vec![], body, elapsed_ms: 0 }
    }

    #[test]
    fn display_json() {
        assert!(matches!(resp(b"{\"a\":1}".to_vec()).display(), DisplayBody::Json(_)));
    }

    #[test]
    fn display_binary() {
        assert!(matches!(resp(vec![0xff, 0xfe, 0x00]).display(), DisplayBody::Binary(3)));
    }

    #[test]
    fn display_truncated() {
        match resp(vec![b'a'; 6 * 1024 * 1024]).display() {
            DisplayBody::Text { text, truncated } => {
                assert!(truncated);
                assert_eq!(text.len(), MAX_DISPLAY);
            }
            _ => panic!("expected text"),
        }
    }

    /// One-shot server: answers the first connection with `reply` (or never, if None).
    fn serve(reply: Option<&'static str>) -> String {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = l.local_addr().unwrap();
        std::thread::spawn(move || {
            let (mut s, _) = l.accept().unwrap();
            let mut buf = [0u8; 4096];
            let _ = s.read(&mut buf);
            match reply {
                Some(r) => s.write_all(r.as_bytes()).unwrap(),
                None => std::thread::sleep(Duration::from_secs(5)),
            }
        });
        format!("http://{addr}/")
    }

    #[test]
    fn send_roundtrip() {
        let url = serve(Some("HTTP/1.1 201 Created\r\nContent-Length: 2\r\nX-K: v\r\n\r\nok"));
        let r = send(&client(Duration::from_secs(5)), &req(&url), &no_vars()).unwrap();
        assert_eq!(r.status, 201);
        assert_eq!(r.reason, "Created");
        assert_eq!(r.body, b"ok");
        assert!(r.headers.iter().any(|(k, v)| k == "x-k" && v == "v"));
    }

    #[test]
    fn send_timeout() {
        let url = serve(None);
        let start = std::time::Instant::now();
        let err = send(&client(Duration::from_millis(300)), &req(&url), &no_vars()).unwrap_err();
        assert!(start.elapsed() < Duration::from_secs(2));
        assert!(err.to_lowercase().contains("timed out") || err.to_lowercase().contains("timeout"), "{err}");
    }
}
