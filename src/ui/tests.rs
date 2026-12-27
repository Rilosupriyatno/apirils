//! Headless UI tests: drive the real ApirilsApp through egui_kittest (AccessKit tree),
//! clicking buttons by their visible labels like a user would.
use super::*;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::time::{Duration, Instant};

/// One-shot-per-connection HTTP server on 127.0.0.1. Each connection answers `body`
/// after `delay`. Returns base URL.
fn server(body: &'static [u8], ctype: &'static str, delay: Duration) -> String {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = l.local_addr().unwrap();
    std::thread::spawn(move || {
        for s in l.incoming() {
            let Ok(mut s) = s else { continue };
            std::thread::spawn(move || {
                let mut buf = [0u8; 4096];
                let _ = s.read(&mut buf);
                std::thread::sleep(delay);
                let head = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = s.write_all(head.as_bytes());
                let _ = s.write_all(body);
            });
        }
    });
    format!("http://{addr}")
}

fn app(dir: &std::path::Path) -> ApirilsApp {
    ApirilsApp::new(store::load(dir))
}

fn harness(app: ApirilsApp) -> Harness<'static, ApirilsApp> {
    Harness::builder()
        .with_size([1200.0, 780.0])
        .build_ui_state(|ui, app: &mut ApirilsApp| app.show(ui), app)
}

/// Step frames until `cond` holds or 5 s pass (background HTTP threads need real time).
fn wait_for(h: &mut Harness<'static, ApirilsApp>, mut cond: impl FnMut(&mut Harness<'static, ApirilsApp>) -> bool) {
    let start = Instant::now();
    while !cond(h) {
        assert!(start.elapsed() < Duration::from_secs(5), "timed out waiting for UI condition");
        std::thread::sleep(Duration::from_millis(20));
        h.step();
    }
}

#[test]
fn ui_send_shows_status_and_json() {
    let dir = tempfile::tempdir().unwrap();
    let base = server(br#"{"hello":"world"}"#, "application/json", Duration::ZERO);
    let mut h = harness(app(dir.path()));
    h.state_mut().current.url = format!("{base}/x");
    h.run();
    h.get_by_label("Send").click();
    h.run();
    wait_for(&mut h, |h| h.query_by_label_contains("200").is_some());
    h.run();
    assert!(h.query_by_label_contains("hello").is_some(), "JSON key not rendered");
    assert_eq!(h.state().ws.history.len(), 1, "send must be recorded in history");
}

#[test]
fn ui_unreachable_host_shows_error_not_panic() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = harness(app(dir.path()));
    h.state_mut().current.url = "http://127.0.0.1:1/".into();
    h.run();
    h.get_by_label("Send").click();
    h.run();
    wait_for(&mut h, |h| h.query_by_label_contains("Error:").is_some());
    assert!(h.query_by_label("Send").is_some());
}

#[test]
fn ui_cancel_returns_to_send_immediately() {
    let dir = tempfile::tempdir().unwrap();
    let base = server(b"late", "text/plain", Duration::from_secs(3));
    let mut h = harness(app(dir.path()));
    h.state_mut().current.url = base;
    h.run();
    h.get_by_label("Send").click();
    h.run_steps(3); // spinner repaints forever while in flight
    assert!(h.query_by_label_contains("Mengirim").is_some());
    h.get_by_label("Cancel").click();
    h.run();
    assert!(h.query_by_label("Send").is_some(), "Send button must return right after Cancel");
    assert!(h.query_by_label_contains("Mengirim").is_none());
}

#[test]
fn ui_binary_response_is_labelled() {
    let dir = tempfile::tempdir().unwrap();
    let base = server(&[0x89, b'P', b'N', b'G', 0xff, 0xfe, 0x00], "image/png", Duration::ZERO);
    let mut h = harness(app(dir.path()));
    h.state_mut().current.url = base;
    h.run();
    h.get_by_label("Send").click();
    h.run();
    wait_for(&mut h, |h| h.query_by_label_contains("Binary").is_some());
}

#[test]
fn ui_cmd_s_saves_new_request_into_new_collection() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = harness(app(dir.path()));
    h.state_mut().current.name = "Ping".into();
    h.run();
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::S);
    h.run();
    h.get_by_label("+ Koleksi baru").click();
    h.run();
    let ws = store::load(dir.path());
    assert_eq!(ws.collections.len(), 1);
    assert!(ws.collections[0].find_request(&h.state().current.id).is_some());
    assert!(!h.state().is_dirty());
}

#[test]
fn ui_switching_with_unsaved_edits_asks_first() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = app(dir.path());
    let ci = a.new_collection("Demo");
    let mut one = Request::default();
    one.name = "One".into();
    let mut two = Request::default();
    two.name = "Two".into();
    a.ws.collections[ci].items = vec![Node::Request(one.clone()), Node::Request(two)];
    a.save_collection(ci);
    a.request_open(one);
    let mut h = harness(a);
    h.run();
    h.state_mut().current.url = "http://edited".into();
    h.run();
    h.get_by_label_contains("Two").click();
    h.run();
    assert!(h.query_by_label("Buang").is_some(), "unsaved-changes dialog must appear");
    h.get_by_label("Batal").click();
    h.run();
    assert_eq!(h.state().current.url, "http://edited", "Batal must keep the edits");
    h.get_by_label_contains("Two").click();
    h.run();
    h.get_by_label("Simpan").click();
    h.run();
    assert_eq!(h.state().current.name, "Two");
    let saved = store::load(dir.path());
    let one_saved = saved.collections[0].items.iter().find_map(|n| match n {
        Node::Request(r) if r.name == "One" => Some(r.url.clone()),
        _ => None,
    });
    assert_eq!(one_saved.as_deref(), Some("http://edited"), "Simpan must write edits to disk");
}

#[test]
fn ui_startup_warnings_visible() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("collections")).unwrap();
    std::fs::write(dir.path().join("collections/Bad.json"), "{broken").unwrap();
    let mut h = harness(app(dir.path()));
    h.run();
    assert!(h.query_by_label_contains("Bad.json").is_some(), "corrupt-file warning must be shown");
    assert_eq!(std::fs::read_to_string(dir.path().join("collections/Bad.json")).unwrap(), "{broken");
}

#[test]
fn ui_history_tab_reopens_request() {
    let dir = tempfile::tempdir().unwrap();
    let base = server(b"ok", "text/plain", Duration::ZERO);
    let mut h = harness(app(dir.path()));
    h.state_mut().current.url = format!("{base}/hist");
    h.run();
    h.get_by_label("Send").click();
    h.run();
    wait_for(&mut h, |h| h.state().ws.history.len() == 1 && h.query_by_label_contains("Mengirim").is_none());
    h.get_by_label_contains("Riwayat").click();
    h.run();
    h.get_by_label_contains("/hist").click();
    h.run();
    assert!(h.state().current.url.ends_with("/hist"));
}
