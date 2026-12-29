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
    let h = Harness::builder()
        .with_size([1200.0, 780.0])
        .build_ui_state(|ui, app: &mut ApirilsApp| app.show(ui), app);
    super::configure(&h.ctx); // same setup as main()
    h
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
    h.run_steps(2); // a background request repaints on arrival; don't wait for "settled"
    wait_for(&mut h, |h| h.query_by_label_contains("200").is_some());
    h.run_steps(2);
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
    h.run_steps(2); // a background request repaints on arrival; don't wait for "settled"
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
    h.run_steps(2); // a background request repaints on arrival; don't wait for "settled"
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
    let one = Request { name: "One".into(), ..Request::default() };
    let two = Request { name: "Two".into(), ..Request::default() };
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
    h.run_steps(2); // a background request repaints on arrival; don't wait for "settled"
    wait_for(&mut h, |h| h.state().ws.history.len() == 1 && h.query_by_label_contains("Mengirim").is_none());
    h.get_by_label_contains("Riwayat").click();
    h.run();
    h.get_by_label_contains("/hist").click();
    h.run();
    assert!(h.state().current.url.ends_with("/hist"));
}

/// App with one saved collection "Demo" holding requests One and Two; One is open.
fn app_with_two(dir: &std::path::Path) -> ApirilsApp {
    let mut a = app(dir);
    let ci = a.new_collection("Demo");
    let one = Request { name: "One".into(), ..Request::default() };
    let two = Request { name: "Two".into(), ..Request::default() };
    a.ws.collections[ci].items = vec![Node::Request(one.clone()), Node::Request(two)];
    a.save_collection(ci);
    a.request_open(one);
    a
}

#[test]
fn ui_url_keeps_focus_when_request_becomes_dirty() {
    // Found in the real window: the first keystroke into a saved request showed the
    // "belum disimpan" line, which shifted widget ids and dropped the URL field's focus.
    let dir = tempfile::tempdir().unwrap();
    let mut h = harness(app_with_two(dir.path()));
    h.run();
    h.get_by_role_and_label(egui::accesskit::Role::TextInput, "URL").click();
    h.run();
    h.get_by_role_and_label(egui::accesskit::Role::TextInput, "URL").type_text("h");
    h.run();
    h.get_by_role_and_label(egui::accesskit::Role::TextInput, "URL").type_text("ttp://x");
    h.run();
    assert_eq!(h.state().current.url, "http://x", "typing must continue after the request turns dirty");
}

#[test]
fn ui_rename_submits_on_enter() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = app_with_two(dir.path());
    a.rename = Some(sidebar::Rename { coll: 0, path: vec![1], text: "Two".into() });
    let mut h = harness(a);
    h.run();
    h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Ganti nama").type_text("!");
    h.run();
    h.key_press(egui::Key::Enter);
    h.run();
    assert!(h.state().rename.is_none(), "Enter must close the rename dialog");
    let Node::Request(r) = &h.state().ws.collections[0].items[1] else { panic!() };
    assert_eq!(r.name, "Two!");
}

#[test]
fn ui_response_stays_with_the_request_that_sent_it() {
    let dir = tempfile::tempdir().unwrap();
    let base = server(b"from-one", "text/plain", Duration::from_millis(300));
    let mut a = app_with_two(dir.path());
    a.ws.collections[0].items[0] = {
        let Node::Request(mut r) = a.ws.collections[0].items[0].clone() else { panic!() };
        r.url = base;
        a.current = r.clone();
        Node::Request(r)
    };
    let mut h = harness(a);
    h.run();
    h.get_by_label("Send").click();
    h.run_steps(2);
    h.get_by_label_contains("Two").click();
    h.run_steps(2);
    assert!(h.query_by_label("Send").is_some(), "request Two is not in flight");
    wait_for(&mut h, |h| h.state().ws.history.len() == 1);
    h.run();
    assert_eq!(h.state().current.name, "Two");
    assert!(h.state().response.is_none(), "One's response must not show under Two");
    assert!(h.query_by_label_contains("from-one").is_none());
}

#[test]
fn quitting_keeps_unsaved_edits_for_next_launch() {
    let dir = tempfile::tempdir().unwrap();
    // Saved request with unsaved edits.
    let mut a = app_with_two(dir.path());
    a.current.url = "http://edited".into();
    a.persist_state(); // what on_exit does
    let b = app(dir.path());
    assert_eq!(b.current.name, "One");
    assert_eq!(b.current.url, "http://edited");
    assert!(b.is_dirty(), "restored draft is still unsaved");
    // Never-saved request.
    let mut c = app(tempfile::tempdir().unwrap().path());
    let dir2 = tempfile::tempdir().unwrap();
    c.ws.root = dir2.path().to_path_buf();
    c.current.url = "http://scratch".into();
    c.persist_state();
    assert_eq!(app(dir2.path()).current.url, "http://scratch");
}

#[test]
fn ui_save_picker_never_overwrites_corrupt_file() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("collections")).unwrap();
    std::fs::write(dir.path().join("collections/Koleksi saya.json"), "{broken").unwrap();
    let mut h = harness(app(dir.path()));
    h.state_mut().current.name = "Ping".into();
    h.run();
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::S);
    h.run();
    h.get_by_label("+ Koleksi baru").click();
    h.run();
    assert_eq!(std::fs::read_to_string(dir.path().join("collections/Koleksi saya.json")).unwrap(), "{broken");
    assert_eq!(h.state().ws.collections[0].name, "Koleksi saya (2)");
}

#[test]
fn ui_invalid_json_message_stays_visible() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = app(dir.path());
    a.current.body = Body::Json("{bad".into());
    a.request_tab = request::Tab::Body;
    let mut h = harness(a);
    h.run();
    h.get_by_label("Rapikan").click();
    h.run();
    h.run();
    assert!(h.query_by_label_contains("JSON tidak valid").is_some());
}

#[test]
fn ui_opening_history_entry_is_not_dirty() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = app(dir.path());
    a.ws.history.push(HistoryEntry {
        at_unix: 1,
        request: Request { name: "Old".into(), url: "http://x".into(), ..Request::default() },
        status: Some(200),
        elapsed_ms: 1,
    });
    a.sidebar_tab = sidebar::Tab::History;
    let mut h = harness(a);
    h.run();
    h.get_by_label_contains("http://x").click();
    h.run();
    assert_eq!(h.state().current.url, "http://x");
    assert!(!h.state().is_dirty());
    h.get_by_label_contains("http://x").click();
    h.run();
    assert!(h.state().pending_open.is_none(), "no unsaved prompt for an untouched history entry");
}

#[test]
fn ui_save_from_unsaved_prompt_then_opens_target() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = app_with_two(dir.path());
    a.request_open(Request { name: "Scratch".into(), url: "http://s".into(), ..Request::default() });
    a.current.url = "http://edited".into();
    let mut h = harness(a);
    h.run();
    h.get_by_label_contains("Two").click();
    h.run();
    h.get_by_label("Simpan").click();
    h.run();
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Demo").click();
    h.run();
    assert_eq!(h.state().current.name, "Two", "the request the user clicked opens after saving");
}

#[test]
fn failed_write_keeps_unsaved_marker() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = app_with_two(dir.path());
    a.current.url = "http://edited".into();
    std::fs::remove_dir_all(dir.path().join("collections")).unwrap();
    std::fs::write(dir.path().join("collections"), "not a dir").unwrap();
    a.save_current();
    assert!(a.is_dirty(), "disk write failed, so the edit is still unsaved");
    assert!(a.status_msg.is_some());
}

#[test]
fn ui_env_editor_follows_active_env() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = app(dir.path());
    for n in ["A", "B"] {
        let e = Environment { name: n.into(), vars: vec![] };
        store::save_environment(dir.path(), &e).unwrap();
        a.ws.environments.push(e);
    }
    a.ws.state.active_env = Some("A".into());
    a.env_editor = true;
    a.env_name_buf = "A".into();
    let mut h = harness(a);
    h.run();
    h.state_mut().ws.state.active_env = Some("B".into());
    h.run();
    assert_eq!(h.state().env_name_buf, "B");
}

#[test]
fn ui_timeout_is_adjustable_and_persisted() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = harness(app(dir.path()));
    h.run();
    assert!(h.query_by_label("Timeout (detik)").is_some());
    h.state_mut().timeout_secs = 120;
    h.state_mut().persist_state();
    assert_eq!(app(dir.path()).timeout_secs, 120);
}

#[test]
fn ui_env_var_fields_are_wide_enough_to_read() {
    // Found in the real window: env editor key/value fields rendered ~40px wide.
    let dir = tempfile::tempdir().unwrap();
    let mut a = app(dir.path());
    let e = Environment { name: "A".into(), vars: vec![KeyValue::new("base", "http://127.0.0.1:8765")] };
    store::save_environment(dir.path(), &e).unwrap();
    a.ws.environments.push(e);
    a.ws.state.active_env = Some("A".into());
    a.env_editor = true;
    a.env_name_buf = "A".into();
    let mut h = harness(a);
    h.run();
    let value = h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Value");
    assert!(value.rect().width() >= 300.0, "value field is {}px wide", value.rect().width());
}

#[test]
fn ui_body_keeps_focus_when_unknown_var_warning_appears() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = app_with_two(dir.path());
    a.current.body = Body::Json(String::new());
    a.request_tab = request::Tab::Body;
    let mut h = harness(a);
    h.run();
    h.get_by_role_and_label(egui::accesskit::Role::MultilineTextInput, "Body").click();
    h.run();
    h.get_by_role_and_label(egui::accesskit::Role::MultilineTextInput, "Body").type_text("{{x}}");
    h.run();
    h.get_by_role_and_label(egui::accesskit::Role::MultilineTextInput, "Body").type_text("!");
    h.run();
    assert_eq!(h.state().current.body, Body::Json("{{x}}!".into()));
}

fn app_with_history(dir: &std::path::Path) -> ApirilsApp {
    let mut a = app(dir);
    for p in ["/satu", "/dua"] {
        let request = Request { url: format!("http://x{p}"), ..Request::default() };
        store::push_history(&mut a.ws.history, HistoryEntry { at_unix: 0, request, status: Some(200), elapsed_ms: 1 });
    }
    store::save_history(dir, &a.ws.history).unwrap();
    a.sidebar_tab = sidebar::Tab::History;
    a
}

#[test]
fn ui_history_can_be_cleared() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = harness(app_with_history(dir.path()));
    h.run();
    h.get_by_label("Hapus semua").click();
    h.run();
    h.get_by_label("Batal").click();
    h.run();
    assert_eq!(h.state().ws.history.len(), 2, "Batal keeps history");
    h.get_by_label("Hapus semua").click();
    h.run();
    h.get_by_label("Hapus").click();
    h.run();
    assert!(h.state().ws.history.is_empty());
    assert!(store::load(dir.path()).history.is_empty(), "cleared history must be written to disk");
}

#[test]
fn ui_history_entry_can_be_deleted() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = harness(app_with_history(dir.path()));
    h.run();
    h.get_by_label_contains("/dua").click_secondary();
    h.run();
    h.get_by_label("Hapus dari riwayat").click();
    h.run();
    let left: Vec<String> = h.state().ws.history.iter().map(|e| e.request.url.clone()).collect();
    assert_eq!(left, ["http://x/satu"]);
    assert_eq!(store::load(dir.path()).history.len(), 1);
}

#[test]
fn ui_shortcut_hints_name_the_platform_modifier() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = harness(app(dir.path()));
    h.run();
    let want = format!("{}+S", super::MOD_KEY);
    assert!(h.query_by_label_contains(&want).is_some(), "hint must say {want}");
    if !cfg!(target_os = "macos") {
        assert!(h.query_by_label_contains("Cmd+").is_none(), "no Mac-only key names on Windows/Linux");
    }
}

#[test]
fn ui_idle_with_focused_text_field_requests_no_repaint() {
    // A blinking cursor makes egui repaint twice a second forever: about 20% CPU on a
    // software-rendered Linux desktop for an app that is just sitting there.
    let ctx = egui::Context::default();
    super::configure(&ctx);
    let mut text = String::from("http://x");
    let id = egui::Id::unique("field");
    let frame = |ctx: &egui::Context, text: &mut String| {
        let mut out = ctx.run_ui(Default::default(), |ui| {
            ui.add(egui::TextEdit::singleline(text).id(id));
        });
        out.textures_delta.clear();
        out
    };
    frame(&ctx, &mut text);
    ctx.memory_mut(|m| m.request_focus(id));
    frame(&ctx, &mut text);
    let out = frame(&ctx, &mut text);
    let delay = out.viewport_output[&egui::ViewportId::ROOT].repaint_delay;
    assert!(ctx.memory(|m| m.has_focus(id)), "field must be focused for this test");
    assert_eq!(delay, std::time::Duration::MAX, "idle app asked to repaint after {delay:?}");
}

#[test]
fn ui_new_request_button_opens_blank_request() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = harness(app_with_two(dir.path()));
    h.run();
    let before = h.state().current.id.clone();
    h.get_by_label_contains("Request baru").click();
    h.run();
    assert_ne!(h.state().current.id, before);
    assert!(h.state().location().is_none(), "the new request is not saved anywhere yet");
}

#[test]
fn ui_header_save_button_saves_edits() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = harness(app_with_two(dir.path()));
    h.run();
    assert!(h.query_by_label("Tersimpan").is_some());
    h.state_mut().current.url = "http://edited".into();
    h.run();
    h.get_by_label("Simpan perubahan").click();
    h.run();
    assert!(!h.state().is_dirty());
    let Node::Request(r) = &store::load(dir.path()).collections[0].items[0] else { panic!() };
    assert_eq!(r.url, "http://edited");
}

#[test]
fn ui_sidebar_search_filters_requests_and_history() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = app_with_two(dir.path());
    a.ws.collections[0].items.push(Node::Folder {
        name: "Admin".into(),
        children: vec![Node::Request(Request { name: "Hapus akun".into(), ..Request::default() })],
    });
    let mut h = harness(a);
    h.run();
    h.state_mut().sidebar_filter = "hapus".into();
    h.run();
    assert!(h.query_by_label_contains("Hapus akun").is_some(), "matches inside folders are shown, folder opened");
    assert!(h.query_by_label_contains("Two").is_none(), "non-matching requests are hidden");
    h.state_mut().sidebar_filter = "zzz".into();
    h.run();
    assert!(h.query_by_label_contains("Tidak ada request yang cocok").is_some());
}

#[test]
fn ui_request_failure_explains_itself() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = app(dir.path());
    a.response = Some(Err("connection refused".into()));
    let mut h = harness(a);
    h.run();
    assert!(h.query_by_label("Request gagal").is_some());
    assert!(h.query_by_label_contains("connection refused").is_some());
}
