use super::request::kv_table;
use super::{ApirilsApp, Confirm, theme};
use crate::model::*;
use crate::{postman, store};
use eframe::egui;

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum Tab {
    #[default]
    Collections,
    History,
}

/// Tree interaction, applied after drawing so the tree is not borrowed while it changes.
enum TreeAction {
    Open(usize, NodePath),
    NewRequest(usize, NodePath),
    NewFolder(usize, NodePath),
    /// Empty path = the collection itself.
    Rename(usize, NodePath),
    Delete(usize, NodePath),
}

pub struct Rename {
    pub coll: usize,
    pub path: NodePath,
    pub text: String,
}

pub fn show(ui: &mut egui::Ui, app: &mut ApirilsApp) {
    let new = egui::Button::new("+  Request baru").min_size(egui::vec2(ui.available_width(), 30.0));
    if ui.add(new).on_hover_text("Buka request kosong").clicked() {
        app.request_open(Request::default());
    }
    ui.add_space(8.0);
    env_picker(ui, app);
    ui.add_space(10.0);
    let tabs = [(Tab::Collections, "Koleksi".to_string()), (Tab::History, format!("Riwayat ({})", app.ws.history.len()))];
    theme::tab_bar(ui, &mut app.sidebar_tab, &tabs, |_| {});
    let search = egui::TextEdit::singleline(&mut app.sidebar_filter)
        .id_salt("sidebar_filter")
        .hint_text(match app.sidebar_tab {
            Tab::Collections => "Cari request…",
            Tab::History => "Cari di riwayat…",
        })
        .desired_width(f32::INFINITY);
    let r = ui.add(search);
    r.widget_info(|| {
        let mut info = egui::WidgetInfo::text_edit(true, "", "", "");
        info.label = Some("Cari".into());
        info
    });
    ui.add_space(4.0);
    match app.sidebar_tab {
        Tab::Collections => collections(ui, app),
        Tab::History => history(ui, app),
    }
}

fn env_picker(ui: &mut egui::Ui, app: &mut ApirilsApp) {
    let env_label = ui.small("ENVIRONMENT").id;
    ui.horizontal(|ui| {
        let before = app.ws.state.active_env.clone();
        let buttons = if before.is_some() { 110.0 } else { 60.0 };
        egui::ComboBox::from_id_salt("env")
            .width(ui.available_width() - buttons)
            .selected_text(before.clone().unwrap_or_else(|| "Tanpa env".into()))
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut app.ws.state.active_env, None, "Tanpa env");
                for e in &app.ws.environments {
                    ui.selectable_value(&mut app.ws.state.active_env, Some(e.name.clone()), &e.name);
                }
            })
            .response
            .labelled_by(env_label);
        if app.ws.state.active_env != before {
            app.persist_state();
        }
        if app.ws.state.active_env.is_some() && ui.button("Edit").on_hover_text("Ubah variabel environment ini").clicked() {
            app.env_editor = true;
            app.env_name_buf = app.ws.state.active_env.clone().unwrap_or_default();
        }
        if ui.button("+").on_hover_text("Buat environment baru").clicked() {
            let name = app.ws.environment_name("Env baru", None);
            let env = Environment { name: name.clone(), vars: vec![KeyValue::new("base", "")] };
            app.report(store::save_environment(&app.ws.root, &env), "menyimpan environment");
            app.ws.environments.push(env);
            app.ws.state.active_env = Some(name.clone());
            app.persist_state();
            app.env_editor = true;
            app.env_name_buf = name;
        }
    });
}

fn collections(ui: &mut egui::Ui, app: &mut ApirilsApp) {
    ui.horizontal(|ui| {
        if ui.button("+ Koleksi").on_hover_text("Buat koleksi kosong").clicked() {
            app.new_collection("Koleksi baru");
        }
        if ui.button("Import Postman…").on_hover_text("Import file koleksi Postman v2.1 (.json)").clicked() {
            import_postman(app);
        }
    });
    ui.add_space(2.0);
    let current = app.location();
    let query = app.sidebar_filter.trim().to_lowercase();
    let mut action = None;
    egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        let mut shown = 0;
        for (ci, c) in app.ws.collections.iter().enumerate() {
            if !query.is_empty() && !c.items.iter().any(|n| matches(n, &query)) {
                continue;
            }
            shown += 1;
            let header = egui::CollapsingHeader::new(egui::RichText::new(&c.name).strong())
                .id_salt(("coll", ci, &c.name))
                .default_open(true)
                .open((!query.is_empty()).then_some(true))
                .show(ui, |ui| tree(ui, ci, &c.items, &mut Vec::new(), current.as_ref(), &query, &mut action));
            header.header_response.on_hover_text("Klik kanan untuk menambah atau mengelola").context_menu(|ui| {
                folder_menu(ui, ci, Vec::new(), &mut action);
            });
        }
        if app.ws.collections.is_empty() {
            ui.add_space(8.0);
            ui.weak(format!("Belum ada koleksi. Simpan request dengan {}+S, atau import dari Postman.", super::MOD_KEY));
        } else if shown == 0 {
            ui.add_space(8.0);
            ui.weak("Tidak ada request yang cocok.");
        }
    });
    if let Some(a) = action {
        apply(app, a);
    }
}

fn folder_menu(ui: &mut egui::Ui, ci: usize, path: NodePath, action: &mut Option<TreeAction>) {
    if ui.button("Request baru").clicked() {
        *action = Some(TreeAction::NewRequest(ci, path.clone()));
    }
    if ui.button("Folder baru").clicked() {
        *action = Some(TreeAction::NewFolder(ci, path.clone()));
    }
    ui.separator();
    if ui.button("Ganti nama").clicked() {
        *action = Some(TreeAction::Rename(ci, path.clone()));
    }
    if ui.button("Hapus").clicked() {
        *action = Some(TreeAction::Delete(ci, path));
    }
}

/// True if `node` is a request whose name or URL contains `query` (lowercase), or a folder holding one.
fn matches(node: &Node, query: &str) -> bool {
    match node {
        Node::Folder { children, .. } => children.iter().any(|n| matches(n, query)),
        Node::Request(r) => r.name.to_lowercase().contains(query) || r.url.to_lowercase().contains(query),
    }
}

/// "GET    Name": the method in its color, padded so names line up.
fn request_row(ui: &egui::Ui, method: Method, rest: &str) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    let mono = egui::TextStyle::Monospace.resolve(ui.style());
    let dark = ui.visuals().dark_mode;
    let fmt = |color| egui::TextFormat { font_id: mono.clone(), color, ..Default::default() };
    job.append(&format!("{:<7}", method.as_str()), 0.0, fmt(theme::method_color(method, dark)));
    let body = egui::TextFormat { font_id: egui::TextStyle::Body.resolve(ui.style()), color: ui.visuals().text_color(), ..Default::default() };
    job.append(rest, 0.0, body);
    job
}

fn tree(
    ui: &mut egui::Ui,
    ci: usize,
    nodes: &[Node],
    path: &mut NodePath,
    current: Option<&(usize, NodePath)>,
    query: &str,
    action: &mut Option<TreeAction>,
) {
    for (i, node) in nodes.iter().enumerate() {
        if !query.is_empty() && !matches(node, query) {
            continue;
        }
        path.push(i);
        match node {
            Node::Folder { name, children } => {
                let header = egui::CollapsingHeader::new(name.to_string())
                    .id_salt(("folder", ci, path.clone()))
                    .open((!query.is_empty()).then_some(true))
                    .show(ui, |ui| tree(ui, ci, children, path, current, query, action));
                header.header_response.context_menu(|ui| folder_menu(ui, ci, path.clone(), action));
            }
            Node::Request(r) => {
                let selected = current.is_some_and(|(c, p)| *c == ci && p == path);
                let name = if r.name.is_empty() { "(tanpa nama)" } else { &r.name };
                let label = request_row(ui, r.method, name);
                let resp = ui.add(egui::Button::selectable(selected, label).min_size(egui::vec2(ui.available_width(), 0.0)));
                let resp = if r.url.is_empty() { resp } else { resp.on_hover_text(&r.url) };
                if resp.clicked() {
                    *action = Some(TreeAction::Open(ci, path.clone()));
                }
                resp.context_menu(|ui| {
                    if ui.button("Ganti nama").clicked() {
                        *action = Some(TreeAction::Rename(ci, path.clone()));
                    }
                    if ui.button("Hapus").clicked() {
                        *action = Some(TreeAction::Delete(ci, path.clone()));
                    }
                });
            }
        }
        path.pop();
    }
}

fn apply(app: &mut ApirilsApp, action: TreeAction) {
    match action {
        TreeAction::Open(ci, path) => {
            if let Some(Node::Request(r)) = app.ws.collections[ci].node(&path) {
                app.request_open(r.clone());
            }
        }
        TreeAction::NewRequest(ci, folder) => {
            let req = Request::default();
            if app.ws.collections[ci].insert(&folder, Node::Request(req.clone())).is_some() {
                app.save_collection(ci);
                app.request_open(req);
            }
        }
        TreeAction::NewFolder(ci, folder) => {
            let node = Node::Folder { name: "Folder baru".into(), children: Vec::new() };
            if app.ws.collections[ci].insert(&folder, node).is_some() {
                app.save_collection(ci);
            }
        }
        TreeAction::Rename(ci, path) => {
            let text = match app.ws.collections[ci].node(&path) {
                _ if path.is_empty() => app.ws.collections[ci].name.clone(),
                Some(Node::Folder { name, .. }) => name.clone(),
                Some(Node::Request(r)) => r.name.clone(),
                None => return,
            };
            app.rename = Some(Rename { coll: ci, path, text });
        }
        TreeAction::Delete(ci, path) => app.confirm = Some(Confirm::DeleteNode(ci, path)),
    }
}

fn history(ui: &mut egui::Ui, app: &mut ApirilsApp) {
    let mut open = None;
    let mut delete = None;
    if !app.ws.history.is_empty() && ui.button("Hapus semua").on_hover_text("Hapus seluruh riwayat").clicked() {
        app.confirm = Some(Confirm::ClearHistory);
    }
    let query = app.sidebar_filter.trim().to_lowercase();
    let now = super::now_unix();
    egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        let mut shown = 0;
        for (i, h) in app.ws.history.iter().enumerate() {
            if !query.is_empty() && !h.request.url.to_lowercase().contains(&query) && !h.request.name.to_lowercase().contains(&query) {
                continue;
            }
            shown += 1;
            let status = h.status.map(|s| s.to_string()).unwrap_or_else(|| "ERR".into());
            let color = h.status.map(super::response::status_color).unwrap_or(ui.visuals().error_fg_color);
            ui.horizontal(|ui| {
                ui.colored_label(color, egui::RichText::new(format!("{status:<3}")).monospace().strong());
                let row = ui.add(egui::Button::selectable(false, request_row(ui, h.request.method, &h.request.url)).truncate());
                let row = row.on_hover_text(format!("{} · {} ms", ago(now, h.at_unix), h.elapsed_ms));
                if row.clicked() {
                    open = Some(i);
                }
                row.context_menu(|ui| {
                    if ui.button("Hapus dari riwayat").clicked() {
                        delete = Some(i);
                        ui.close();
                    }
                });
            });
        }
        if app.ws.history.is_empty() {
            ui.add_space(8.0);
            ui.weak("Belum ada riwayat. Setiap request yang dikirim muncul di sini.");
        } else if shown == 0 {
            ui.add_space(8.0);
            ui.weak("Tidak ada yang cocok.");
        }
    });
    if let Some(i) = delete {
        app.delete_history(Some(i));
        return;
    }
    if let Some(i) = open {
        // A copy with a fresh id, so saving it creates a new request instead of overwriting.
        let req = Request { id: new_id(), ..app.ws.history[i].request.clone() };
        app.request_open(req);
    }
}

/// "baru saja", "5 mnt lalu", "3 jam lalu", "2 hari lalu".
fn ago(now: u64, then: u64) -> String {
    let s = now.saturating_sub(then);
    match s {
        0..60 => "baru saja".into(),
        60..3600 => format!("{} mnt lalu", s / 60),
        3600..86400 => format!("{} jam lalu", s / 3600),
        _ => format!("{} hari lalu", s / 86400),
    }
}

fn import_postman(app: &mut ApirilsApp) {
    let Some(path) = rfd::FileDialog::new().add_filter("Postman collection", &["json"]).pick_file() else {
        return;
    };
    let text = match std::fs::read_to_string(&path) {
        Ok(t) => t,
        Err(e) => return app.status_msg = Some(format!("Gagal membaca {}: {e}", path.display())),
    };
    let (mut coll, env, warnings) = match postman::import(&text) {
        Ok(x) => x,
        Err(e) => return app.status_msg = Some(format!("Import gagal: {e}")),
    };
    coll.name = app.ws.collection_name(&coll.name, None);
    let mut msg = format!("Koleksi \"{}\" diimport.", coll.name);
    app.report(store::save_collection(&app.ws.root, &coll), "menyimpan koleksi");
    app.ws.collections.push(coll);
    if let Some(mut env) = env {
        env.name = app.ws.environment_name(&env.name, None);
        msg.push_str(&format!(" Environment \"{}\" dibuat.", env.name));
        app.report(store::save_environment(&app.ws.root, &env), "menyimpan environment");
        app.ws.environments.push(env);
    }
    if !warnings.is_empty() {
        msg.push_str(&format!(" Tidak didukung: {}", warnings.join("; ")));
    }
    // Keep a save error from `report` visible instead of overwriting it.
    if app.status_msg.as_deref().is_none_or(|m| !m.starts_with("Gagal")) {
        app.status_msg = Some(msg);
    }
}

/// Floating windows owned by the sidebar: rename dialog and environment editor.
pub fn windows(ctx: &egui::Context, app: &mut ApirilsApp) {
    rename_window(ctx, app);
    env_window(ctx, app);
}

fn rename_window(ctx: &egui::Context, app: &mut ApirilsApp) {
    let Some(rename) = &mut app.rename else { return };
    let mut done = None;
    egui::Modal::new(egui::Id::unique("rename")).show(ctx, |ui| {
        ui.set_width(340.0);
        let heading = ui.heading("Ganti nama").id;
        let r = ui.add(egui::TextEdit::singleline(&mut rename.text).desired_width(f32::INFINITY)).labelled_by(heading);
        r.request_focus();
        ui.add_space(8.0);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            // Check Enter directly: request_focus() every frame means lost_focus() never fires.
            if ui.add(theme::primary_button("Simpan")).clicked() || ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                done = Some(true);
            }
            if ui.button("Batal").clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                done = Some(false);
            }
        });
    });
    match done {
        Some(true) => {
            let Rename { coll, path, text } = app.rename.take().unwrap();
            let text = text.trim().to_string();
            if !text.is_empty() {
                app.rename_node(coll, &path, text);
            }
        }
        Some(false) => app.rename = None,
        None => {}
    }
}

fn env_window(ctx: &egui::Context, app: &mut ApirilsApp) {
    if !app.env_editor {
        return;
    }
    let Some(idx) = app.ws.state.active_env.as_ref().and_then(|n| app.ws.environments.iter().position(|e| &e.name == n)) else {
        app.env_editor = false;
        return;
    };
    let active = &app.ws.environments[idx].name;
    if app.env_name_for.as_ref() != Some(active) {
        app.env_name_buf = active.clone();
        app.env_name_for = Some(active.clone());
    }
    let mut open = true;
    let mut changed = false;
    let mut rename_to = None;
    let mut delete = false;
    egui::Window::new("Environment").open(&mut open).default_width(560.0).show(ctx, |ui| {
        ui.horizontal(|ui| {
            let l = ui.label("Nama:").id;
            ui.text_edit_singleline(&mut app.env_name_buf).labelled_by(l);
            let name = app.env_name_buf.trim();
            if ui.add_enabled(!name.is_empty() && name != app.ws.environments[idx].name, egui::Button::new("Ganti nama")).clicked() {
                rename_to = Some(name.to_string());
            }
        });
        ui.separator();
        ui.weak("Pakai di request sebagai {{nama}}, misalnya {{base}}/users. Perubahan langsung tersimpan.");
        ui.add_space(4.0);
        egui::ScrollArea::vertical().max_height(400.0).show(ui, |ui| {
            changed = kv_table(ui, "env_vars", &mut app.ws.environments[idx].vars, "Belum ada variabel.");
        });
        ui.separator();
        let danger = ui.visuals().error_fg_color;
        if ui.add(egui::Button::new(egui::RichText::new("Hapus environment").color(danger))).clicked() {
            delete = true;
        }
    });
    if changed {
        app.report(store::save_environment(&app.ws.root, &app.ws.environments[idx]), "menyimpan environment");
    }
    if let Some(name) = rename_to {
        let old = app.ws.environments[idx].name.clone();
        let name = app.ws.environment_name(&name, Some(&old));
        if !app.report(store::rename_case(&app.ws.root, "environments", &old, &name), "mengganti nama file") {
            return;
        }
        app.ws.environments[idx].name = name.clone();
        // Write the new file before removing the old one, so a failure never loses the variables.
        if app.report(store::save_environment(&app.ws.root, &app.ws.environments[idx]), "menyimpan environment")
            && !store::same_file(&old, &name)
        {
            app.report(store::delete_environment(&app.ws.root, &old), "menghapus file lama");
        }
        app.env_name_buf = name.clone();
        app.ws.state.active_env = Some(name);
        app.persist_state();
    }
    if delete {
        app.confirm = Some(Confirm::DeleteEnv(app.ws.environments[idx].name.clone()));
    }
    app.env_editor = open;
}

#[cfg(test)]
mod tests {
    #[test]
    fn ago_reads_naturally() {
        assert_eq!(super::ago(100, 90), "baru saja");
        assert_eq!(super::ago(1000, 400), "10 mnt lalu");
        assert_eq!(super::ago(10_000, 0), "2 jam lalu");
        assert_eq!(super::ago(200_000, 0), "2 hari lalu");
        assert_eq!(super::ago(0, 50), "baru saja", "clock skew never panics");
    }
}
