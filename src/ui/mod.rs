mod request;
mod response;

use crate::http::{self, SendResult};
use crate::interpolate::unknown_vars;
use crate::model::*;
use crate::store::{self, Workspace};
use eframe::egui;
use response::ResponseView;
use std::collections::HashMap;
use std::sync::mpsc;
use std::time::Duration;

pub struct ApirilsApp {
    pub ws: Workspace,
    pub current: Request,
    /// Where `current` lives: (collection index, path of child indices). `None` = unsaved.
    pub current_loc: Option<(usize, Vec<usize>)>,
    pub response: Option<Result<ResponseView, String>>,
    pub status_msg: Option<String>,
    pub timeout_secs: u64,
    request_tab: request::Tab,
    response_view: response::ViewState,
    ticket: u64,
    in_flight: Option<Request>,
    tx: mpsc::Sender<SendResult>,
    rx: mpsc::Receiver<SendResult>,
}

fn now_unix() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Every piece of user text in a request that may contain `{{vars}}`.
fn request_texts(r: &Request) -> Vec<&str> {
    let mut out = vec![r.url.as_str()];
    for kv in r.params.iter().chain(&r.headers).filter(|kv| kv.enabled) {
        out.extend([kv.key.as_str(), kv.value.as_str()]);
    }
    match &r.body {
        Body::None => {}
        Body::Json(t) | Body::Raw { text: t, .. } => out.push(t),
        Body::Form(rows) => {
            for kv in rows.iter().filter(|kv| kv.enabled) {
                out.extend([kv.key.as_str(), kv.value.as_str()]);
            }
        }
    }
    match &r.auth {
        Auth::None => {}
        Auth::Bearer(t) => out.push(t),
        Auth::Basic { user, pass } => out.extend([user.as_str(), pass.as_str()]),
    }
    out
}

pub fn request_unknown_vars(r: &Request, vars: &HashMap<String, String>) -> Vec<String> {
    let mut all: Vec<String> = Vec::new();
    for t in request_texts(r) {
        for v in unknown_vars(t, vars) {
            if !all.contains(&v) {
                all.push(v);
            }
        }
    }
    all
}

impl ApirilsApp {
    pub fn new(ws: Workspace) -> Self {
        let (tx, rx) = mpsc::channel();
        let status_msg = (!ws.warnings.is_empty()).then(|| ws.warnings.join("\n"));
        ApirilsApp {
            ws,
            current: Request::default(),
            current_loc: None,
            response: None,
            status_msg,
            timeout_secs: http::DEFAULT_TIMEOUT_SECS,
            request_tab: request::Tab::default(),
            response_view: response::ViewState::default(),
            ticket: 0,
            in_flight: None,
            tx,
            rx,
        }
    }

    pub fn active_vars(&self) -> HashMap<String, String> {
        self.ws
            .state
            .active_env
            .as_ref()
            .and_then(|name| self.ws.environments.iter().find(|e| &e.name == name))
            .map(Environment::map)
            .unwrap_or_default()
    }

    fn send(&mut self, ctx: &egui::Context) {
        self.ticket += 1;
        self.in_flight = Some(self.current.clone());
        http::spawn_send(
            self.current.clone(),
            self.active_vars(),
            Duration::from_secs(self.timeout_secs),
            self.ticket,
            self.tx.clone(),
            ctx.clone(),
        );
    }

    fn cancel(&mut self) {
        // The worker keeps running until it finishes or times out; its result is ignored.
        self.ticket += 1;
        self.in_flight = None;
        self.response = Some(Err("Dibatalkan".into()));
    }

    fn poll_results(&mut self) {
        while let Ok((ticket, result)) = self.rx.try_recv() {
            if ticket != self.ticket {
                continue;
            }
            let Some(sent) = self.in_flight.take() else { continue };
            let (status, elapsed_ms) = match &result {
                Ok(r) => (Some(r.status), r.elapsed_ms),
                Err(_) => (None, 0),
            };
            store::push_history(&mut self.ws.history, HistoryEntry { at_unix: now_unix(), request: sent, status, elapsed_ms });
            if let Err(e) = store::save_history(&self.ws.root, &self.ws.history) {
                self.status_msg = Some(format!("Gagal menyimpan riwayat: {e}"));
            }
            self.response = Some(result.map(ResponseView::new));
        }
    }

    fn main_area(&mut self, ui: &mut egui::Ui) {
        let unknown = request_unknown_vars(&self.current, &self.active_vars());
        let in_flight = self.in_flight.is_some();
        let mut action = None;
        egui::Panel::top("request").resizable(true).default_size(300.0).show(ui, |ui| {
            action = request::show(ui, &mut self.current, &unknown, in_flight, &mut self.request_tab);
        });
        egui::CentralPanel::default().show(ui, |ui| {
            response::show(ui, &self.response, in_flight, &mut self.response_view);
        });
        let send_shortcut = ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Enter));
        match action {
            Some(request::Action::Send) => self.send(ui.ctx()),
            Some(request::Action::Cancel) => self.cancel(),
            None if send_shortcut && !in_flight => self.send(ui.ctx()),
            None => {}
        }
    }

    fn status_bar(&mut self, ui: &mut egui::Ui) {
        if self.status_msg.is_none() {
            return;
        }
        egui::Panel::bottom("status").show(ui, |ui| {
            ui.horizontal(|ui| {
                if ui.small_button("✕").clicked() {
                    self.status_msg = None;
                }
                if let Some(msg) = &self.status_msg {
                    ui.label(msg);
                }
            });
        });
    }
}

impl eframe::App for ApirilsApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.poll_results();
        self.status_bar(ui);
        self.main_area(ui);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_vars_across_request() {
        let mut r = Request { url: "{{base}}/x".into(), ..Request::default() };
        r.headers = vec![KeyValue::new("X", "{{a}}"), KeyValue { enabled: false, ..KeyValue::new("Y", "{{off}}") }];
        r.auth = Auth::Bearer("{{token}}".into());
        r.body = Body::Json("{\"k\":\"{{a}}\"}".into());
        let vars: HashMap<String, String> = [("base".to_string(), "h".to_string())].into();
        assert_eq!(request_unknown_vars(&r, &vars), vec!["a", "token"]);
    }
}
