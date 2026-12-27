use super::request::kv_table;
use super::{ApirilsApp, Confirm};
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
    env_picker(ui, app);
    ui.separator();
    ui.horizontal(|ui| {
        ui.selectable_value(&mut app.sidebar_tab, Tab::Collections, "Koleksi");
        ui.selectable_value(&mut app.sidebar_tab, Tab::History, format!("Riwayat ({})", app.ws.history.len()));
    });
    ui.separator();
    match app.sidebar_tab {
        Tab::Collections => collections(ui, app),
        Tab::History => history(ui, app),
    }
}

fn env_picker(ui: &mut egui::Ui, app: &mut ApirilsApp) {
    ui.horizontal(|ui| {
        let env_label = ui.label("Env:").id;
        let before = app.ws.state.active_env.clone();
        egui::ComboBox::from_id_salt("env")
            .width(130.0)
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
        if app.ws.state.active_env.is_some() && ui.button("Edit").on_hover_text("Edit environment").clicked() {
            app.env_editor = true;
            app.env_name_buf = app.ws.state.active_env.clone().unwrap_or_default();
        }
        if ui.button("+").on_hover_text("Environment baru").clicked() {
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
        if ui.button("+ Koleksi").clicked() {
            app.new_collection("Koleksi baru");
        }
        if ui.button("Import Postman…").clicked() {
            import_postman(app);
        }
    });
    let current = app.location();
    let mut action = None;
    egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        for (ci, c) in app.ws.collections.iter().enumerate() {
            let header = egui::CollapsingHeader::new(egui::RichText::new(&c.name).strong())
                .id_salt(("coll", ci, &c.name))
                .default_open(true)
                .show(ui, |ui| tree(ui, ci, &c.items, &mut Vec::new(), current.as_ref(), &mut action));
            header.header_response.context_menu(|ui| {
                folder_menu(ui, ci, Vec::new(), &mut action);
            });
        }
        if app.ws.collections.is_empty() {
            ui.weak(format!("Belum ada koleksi. Simpan request dengan {}+S atau import dari Postman.", super::MOD_KEY));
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

fn tree(
    ui: &mut egui::Ui,
    ci: usize,
    nodes: &[Node],
    path: &mut NodePath,
    current: Option<&(usize, NodePath)>,
    action: &mut Option<TreeAction>,
) {
    for (i, node) in nodes.iter().enumerate() {
        path.push(i);
        match node {
            Node::Folder { name, children } => {
                let header = egui::CollapsingHeader::new(name.to_string())
                    .id_salt(("folder", ci, path.clone()))
                    .show(ui, |ui| tree(ui, ci, children, path, current, action));
                header.header_response.context_menu(|ui| folder_menu(ui, ci, path.clone(), action));
            }
            Node::Request(r) => {
                let selected = current.is_some_and(|(c, p)| *c == ci && p == path);
                let label = egui::RichText::new(format!("{:<6} {}", r.method.as_str(), r.name)).monospace();
                let resp = ui.selectable_label(selected, label);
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
    egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        for (i, h) in app.ws.history.iter().enumerate() {
            let status = h.status.map(|s| s.to_string()).unwrap_or_else(|| "ERR".into());
            let color = h.status.map(super::response::status_color).unwrap_or(egui::Color32::RED);
            ui.horizontal(|ui| {
                ui.colored_label(color, egui::RichText::new(status).monospace());
                let text = format!("{} {}", h.request.method.as_str(), h.request.url);
                let row = ui.selectable_label(false, egui::RichText::new(text).monospace());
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
            ui.weak("Belum ada riwayat.");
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
        let heading = ui.heading("Ganti nama").id;
        let r = ui.text_edit_singleline(&mut rename.text).labelled_by(heading);
        r.request_focus();
        ui.horizontal(|ui| {
            // Check Enter directly: request_focus() every frame means lost_focus() never fires.
            if ui.button("Simpan").clicked() || ui.input(|i| i.key_pressed(egui::Key::Enter)) {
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
        ui.label("Pakai di request sebagai {{nama}}.");
        egui::ScrollArea::vertical().max_height(400.0).show(ui, |ui| {
            changed = kv_table(ui, "env_vars", &mut app.ws.environments[idx].vars);
        });
        ui.separator();
        if ui.button("Hapus environment").clicked() {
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
