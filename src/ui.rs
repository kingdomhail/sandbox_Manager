use std::collections::HashMap;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};

use eframe::egui;
use rusqlite::Connection;

use crate::db;
use crate::models::{EnvType, Environment, HyperVVm, SessionLog, SharedFolder};
use crate::system;
use crate::theme::{self, ButtonKind};

use egui_phosphor::regular as icon;

#[derive(Clone, Copy, PartialEq, Eq)]
enum KindFilter {
    All,
    Sandbox,
    HyperV,
}

#[derive(Clone)]
struct Draft {
    id: i64,
    env_type: EnvType,
    hyperv_vm_name: Option<String>,
    name: String,
    description: String,
    github_repo_url: String,
    memory_mb: i32,
    vgpu_enabled: bool,
    isolate_lan: bool,
    disable_clipboard: bool,
    protected_client: bool,
    disable_av: bool,
    auto_install_chrome: bool,
    run_count: i64,
    last_run_at: Option<String>,
    created_at: String,
}

impl Draft {
    fn from_env(env: &Environment) -> Self {
        Self {
            id: env.id,
            env_type: env.env_type,
            hyperv_vm_name: env.hyperv_vm_name.clone(),
            name: env.name.clone(),
            description: env.description.clone(),
            github_repo_url: env.github_repo_url.clone(),
            memory_mb: env.memory_mb.clamp(0, i32::MAX as i64) as i32,
            vgpu_enabled: env.vgpu_enabled,
            isolate_lan: env.isolate_lan,
            disable_clipboard: env.disable_clipboard,
            protected_client: env.protected_client,
            disable_av: env.disable_av,
            auto_install_chrome: env.auto_install_chrome,
            run_count: env.run_count,
            last_run_at: env.last_run_at.clone(),
            created_at: env.created_at.clone(),
        }
    }

    fn to_env(&self) -> Environment {
        Environment {
            id: self.id,
            name: self.name.clone(),
            env_type: self.env_type,
            hyperv_vm_name: self.hyperv_vm_name.clone(),
            description: self.description.clone(),
            memory_mb: i64::from(self.memory_mb),
            vgpu_enabled: self.vgpu_enabled,
            isolate_lan: self.isolate_lan,
            disable_clipboard: self.disable_clipboard,
            protected_client: self.protected_client,
            disable_av: self.disable_av,
            auto_install_chrome: self.auto_install_chrome,
            github_repo_url: self.github_repo_url.clone(),
            run_count: self.run_count,
            last_run_at: self.last_run_at.clone(),
            created_at: self.created_at.clone(),
        }
    }
}

enum WorkResult {
    Feature(Result<bool, String>),
    FeatureEnabled(Result<String, String>),
    Synced(Result<Vec<HyperVVm>, String>),
    Started { id: i64, result: Result<(), String> },
    Stopped { id: i64, result: Result<(), String> },
    Wiped { id: i64, result: Result<(), String> },
    Polled(Result<crate::models::LiveStatus, String>),
}

pub struct SandboxApp {
    db: Option<Connection>,
    db_error: Option<String>,
    envs: Vec<Environment>,
    folders: Vec<SharedFolder>,
    logs: Vec<SessionLog>,
    draft: Option<Draft>,
    selected_id: Option<i64>,
    dirty: bool,
    search: String,
    filter: KindFilter,
    hv_running: HashMap<String, bool>,
    sandbox_running: bool,
    launched_sandbox_id: Option<i64>,
    fallback_sandbox_id: Option<i64>,
    sandbox_feature: Option<bool>,
    status: String,
    status_error: bool,
    dark: bool,
    busy: bool,
    poll_inflight: bool,
    last_poll: Instant,
    tx: Sender<WorkResult>,
    rx: Receiver<WorkResult>,
}

impl SandboxApp {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel();
        let (db, db_error) = match db::open() {
            Ok(conn) => (Some(conn), None),
            Err(err) => (None, Some(err)),
        };
        let mut app = Self {
            db,
            db_error,
            envs: Vec::new(),
            folders: Vec::new(),
            logs: Vec::new(),
            draft: None,
            selected_id: None,
            dirty: false,
            search: String::new(),
            filter: KindFilter::All,
            hv_running: HashMap::new(),
            sandbox_running: false,
            launched_sandbox_id: None,
            fallback_sandbox_id: None,
            sandbox_feature: None,
            status: String::new(),
            status_error: false,
            dark: false,
            busy: false,
            poll_inflight: false,
            last_poll: Instant::now()
                .checked_sub(Duration::from_secs(30))
                .unwrap_or_else(Instant::now),
            tx,
            rx,
        };
        if app.db.is_some() {
            app.reload_list();
            app.spawn_feature_check();
        }
        app
    }

    fn set_status(&mut self, message: impl Into<String>, error: bool) {
        self.status = message.into();
        self.status_error = error;
    }

    fn drain(&mut self) {
        while let Ok(message) = self.rx.try_recv() {
            self.handle(message);
        }
    }

    fn handle(&mut self, message: WorkResult) {
        match message {
            WorkResult::Feature(result) => match result {
                Ok(enabled) => self.sandbox_feature = Some(enabled),
                Err(err) => self.set_status(format!("Could not check Windows Sandbox: {err}"), true),
            },
            WorkResult::FeatureEnabled(result) => {
                self.busy = false;
                match result {
                    Ok(_) => {
                        self.set_status("Enable command finished. Restart Windows if the feature is still off.", false);
                        self.spawn_feature_check();
                    }
                    Err(err) => self.set_status(format!("Could not enable Windows Sandbox: {err}"), true),
                }
            }
            WorkResult::Synced(result) => {
                self.busy = false;
                match result {
                    Ok(vms) => {
                        let count = vms.len();
                        if let Some(conn) = self.db.as_mut() {
                            if let Err(err) = db::sync_hyperv(conn, &vms) {
                                self.set_status(format!("Could not save Hyper-V: {err}"), true);
                                return;
                            }
                        }
                        self.hv_running.clear();
                        for vm in &vms {
                            self.hv_running.insert(vm.name.clone(), vm.is_running());
                        }
                        self.reload_list();
                        self.set_status(format!("Synced {count} Hyper-V virtual machines."), false);
                    }
                    Err(err) => self.set_status(format!("Could not sync Hyper-V: {err}"), true),
                }
            }
            WorkResult::Started { id, result } => {
                self.busy = false;
                match result {
                    Ok(()) => {
                        if let Some(conn) = self.db.as_ref() {
                            let _ = db::mark_started(conn, id);
                            let _ = db::add_log(conn, id, "start", "Started");
                        }
                        if self.envs.iter().any(|env| env.id == id && env.env_type == EnvType::Sandbox) {
                            self.launched_sandbox_id = Some(id);
                            self.sandbox_running = true;
                        }
                        self.set_status("Started.", false);
                        self.reload_list();
                    }
                    Err(err) => {
                        if let Some(conn) = self.db.as_ref() {
                            let _ = db::add_log(conn, id, "start", &format!("Error: {err}"));
                        }
                        self.set_status(format!("Could not start: {err}"), true);
                        self.reload_list();
                    }
                }
            }
            WorkResult::Stopped { id, result } => {
                self.busy = false;
                match result {
                    Ok(()) => {
                        if let Some(conn) = self.db.as_ref() {
                            let _ = db::add_log(
                                conn,
                                id,
                                "stop",
                                "Stopped. Saved configuration and data were kept.",
                            );
                        }
                        if self.envs.iter().any(|env| env.id == id && env.env_type == EnvType::Sandbox) {
                            self.sandbox_running = false;
                            self.launched_sandbox_id = None;
                        }
                        if let Some(name) = self
                            .envs
                            .iter()
                            .find(|env| env.id == id)
                            .and_then(|env| env.hyperv_vm_name.clone())
                        {
                            self.hv_running.insert(name, false);
                        }
                        self.set_status("Stopped. Saved data was kept.", false);
                        self.reload_list();
                    }
                    Err(err) => {
                        if let Some(conn) = self.db.as_ref() {
                            let _ = db::add_log(conn, id, "stop", &format!("Error: {err}"));
                        }
                        self.set_status(format!("Could not stop: {err}"), true);
                        self.reload_list();
                    }
                }
            }
            WorkResult::Wiped { id, result } => {
                self.busy = false;
                match result {
                    Ok(()) => {
                        if let Some(conn) = self.db.as_ref() {
                            let _ = db::add_log(conn, id, "wipe", "Saved sandbox data was deleted on request.");
                        }
                        self.set_status("Saved data deleted. The profile is still here.", false);
                        self.reload_list();
                    }
                    Err(err) => self.set_status(format!("Could not delete saved data: {err}"), true),
                }
            }
            WorkResult::Polled(result) => {
                self.poll_inflight = false;
                match result {
                    Ok(status) => {
                        self.sandbox_running = status.sandbox_running;
                        if !status.sandbox_running {
                            self.launched_sandbox_id = None;
                        }
                        self.hv_running.clear();
                        for vm in status.vms {
                            self.hv_running.insert(vm.name, vm.running);
                        }
                    }
                    Err(err) => {
                        if self.status.is_empty() {
                            self.set_status(format!("Could not refresh status: {err}"), true);
                        }
                    }
                }
            }
        }
    }

    fn kick_poll(&mut self, ctx: &egui::Context) {
        if self.db.is_some() && !self.poll_inflight && self.last_poll.elapsed() >= Duration::from_secs(3) {
            self.spawn_poll();
        }
        if self.busy || self.poll_inflight {
            ctx.request_repaint_after(Duration::from_millis(200));
        } else {
            let remain = Duration::from_secs(3).saturating_sub(self.last_poll.elapsed());
            ctx.request_repaint_after(remain.max(Duration::from_millis(200)));
        }
    }

    fn spawn_feature_check(&mut self) {
        let tx = self.tx.clone();
        thread::spawn(move || {
            let _ = tx.send(WorkResult::Feature(system::sandbox_feature_enabled()));
        });
    }

    fn spawn_poll(&mut self) {
        if self.poll_inflight {
            return;
        }
        self.poll_inflight = true;
        self.last_poll = Instant::now();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let _ = tx.send(WorkResult::Polled(system::poll_status()));
        });
    }

    fn reload_list(&mut self) {
        let listed = match self.db.as_ref() {
            Some(conn) => db::list_environments(conn),
            None => return,
        };
        match listed {
            Ok(envs) => self.envs = envs,
            Err(err) => {
                self.set_status(format!("Could not load profiles: {err}"), true);
                return;
            }
        }
        self.recompute_fallback();
        if let Some(id) = self.selected_id {
            if !self.envs.iter().any(|env| env.id == id) {
                self.selected_id = None;
                self.draft = None;
                self.folders.clear();
                self.logs.clear();
                self.dirty = false;
            } else if !self.dirty {
                self.load_detail(id);
            }
        }
    }

    fn recompute_fallback(&mut self) {
        self.fallback_sandbox_id = self
            .envs
            .iter()
            .filter(|env| env.env_type == EnvType::Sandbox && env.last_run_at.is_some())
            .max_by(|a, b| a.last_run_at.cmp(&b.last_run_at))
            .map(|env| env.id);
    }

    fn load_detail(&mut self, id: i64) {
        let Some(env) = self.envs.iter().find(|env| env.id == id).cloned() else {
            return;
        };
        let (folders, logs) = if let Some(conn) = self.db.as_ref() {
            match (db::list_folders(conn, id), db::list_logs(conn, id, 10)) {
                (Ok(folders), Ok(logs)) => (folders, logs),
                (Err(err), _) | (_, Err(err)) => {
                    self.set_status(format!("Could not load details: {err}"), true);
                    (Vec::new(), Vec::new())
                }
            }
        } else {
            (Vec::new(), Vec::new())
        };
        self.selected_id = Some(id);
        self.folders = folders;
        self.logs = logs;
        self.draft = Some(Draft::from_env(&env));
        self.dirty = false;
    }

    fn is_running(&self, env: &Environment) -> bool {
        match env.env_type {
            EnvType::HyperV => self
                .hv_running
                .get(env.hyperv_vm_name.as_deref().unwrap_or(""))
                .copied()
                .unwrap_or(false),
            EnvType::Sandbox => {
                if !self.sandbox_running {
                    return false;
                }
                if let Some(id) = self.launched_sandbox_id {
                    env.id == id
                } else {
                    self.fallback_sandbox_id == Some(env.id)
                }
            }
        }
    }

    fn filtered_ids(&self) -> Vec<i64> {
        let query = self.search.trim().to_lowercase();
        self.envs
            .iter()
            .filter(|env| {
                let type_ok = match self.filter {
                    KindFilter::All => true,
                    KindFilter::Sandbox => env.env_type == EnvType::Sandbox,
                    KindFilter::HyperV => env.env_type == EnvType::HyperV,
                };
                let text_ok = query.is_empty()
                    || env.name.to_lowercase().contains(&query)
                    || env.description.to_lowercase().contains(&query);
                type_ok && text_ok
            })
            .map(|env| env.id)
            .collect()
    }

    fn save_draft(&mut self) -> Result<(), String> {
        let draft = self.draft.clone().ok_or("No profile selected")?;
        if draft.name.trim().is_empty() {
            return Err("Name cannot be empty".into());
        }
        let env = draft.to_env();
        let folders = self.folders.clone();
        let conn = self.db.as_ref().ok_or("Database is not open")?;
        db::update_environment(conn, &env)?;
        if draft.env_type == EnvType::Sandbox {
            db::replace_folders(conn, draft.id, &folders)?;
        }
        self.dirty = false;
        self.set_status("Saved.", false);
        self.reload_list();
        Ok(())
    }

    fn create_sandbox(&mut self) {
        if self.busy {
            return;
        }
        if self.dirty && self.draft.is_some() {
            if let Err(err) = self.save_draft() {
                self.set_status(format!("Could not save before creating a profile: {err}"), true);
                return;
            }
        }
        let count = self.envs.iter().filter(|env| env.env_type == EnvType::Sandbox).count() + 1;
        let name = format!("Sandbox {count}");
        let Some(conn) = self.db.as_ref() else {
            self.set_status(
                self.db_error.clone().unwrap_or_else(|| "Database is not open".into()),
                true,
            );
            return;
        };
        match db::insert_sandbox(conn, &name) {
            Ok(id) => {
                self.dirty = false;
                self.reload_list();
                self.load_detail(id);
                self.set_status("Sandbox profile created.", false);
            }
            Err(err) => self.set_status(format!("Could not create profile: {err}"), true),
        }
    }

    fn sync_hyperv(&mut self) {
        if self.busy {
            return;
        }
        self.busy = true;
        self.set_status("Syncing Hyper-V...", false);
        let tx = self.tx.clone();
        thread::spawn(move || {
            let _ = tx.send(WorkResult::Synced(system::list_hyperv_vms()));
        });
    }

    fn enable_feature(&mut self) {
        if self.busy {
            return;
        }
        self.busy = true;
        self.set_status("Enabling Windows Sandbox. This can take a few minutes.", false);
        let tx = self.tx.clone();
        thread::spawn(move || {
            let _ = tx.send(WorkResult::FeatureEnabled(system::enable_sandbox_feature()));
        });
    }

    fn start_selected(&mut self) {
        if self.busy {
            return;
        }
        if let Err(err) = self.save_draft() {
            self.set_status(format!("Could not save: {err}"), true);
            return;
        }
        let Some(draft) = self.draft.clone() else {
            return;
        };
        let folders = self.folders.clone();
        match draft.env_type {
            EnvType::Sandbox => {
                if self.sandbox_feature != Some(true) {
                    self.set_status("Windows Sandbox is not enabled.", true);
                    return;
                }
                let env = draft.to_env();
                let id = env.id;
                self.busy = true;
                self.set_status("Starting sandbox...", false);
                let tx = self.tx.clone();
                thread::spawn(move || {
                    let result = system::launch_sandbox(&env, &folders);
                    let _ = tx.send(WorkResult::Started { id, result });
                });
            }
            EnvType::HyperV => {
                let name = draft.hyperv_vm_name.clone().unwrap_or_else(|| draft.name.clone());
                let id = draft.id;
                self.busy = true;
                self.set_status(format!("Starting Hyper-V {name}..."), false);
                let tx = self.tx.clone();
                thread::spawn(move || {
                    let result = system::start_hyperv(&name);
                    let _ = tx.send(WorkResult::Started { id, result });
                });
            }
        }
    }

    fn stop_selected(&mut self) {
        if self.busy {
            return;
        }
        let Some(draft) = self.draft.clone() else {
            return;
        };
        self.busy = true;
        self.set_status("Stopping...", false);
        let tx = self.tx.clone();
        thread::spawn(move || {
            let result = match draft.env_type {
                EnvType::Sandbox => system::stop_sandbox(draft.id),
                EnvType::HyperV => {
                    let name = draft.hyperv_vm_name.clone().unwrap_or(draft.name);
                    system::stop_hyperv(&name)
                }
            };
            let _ = tx.send(WorkResult::Stopped { id: draft.id, result });
        });
    }

    fn delete_selected(&mut self) {
        if self.busy {
            return;
        }
        let Some(draft) = self.draft.clone() else {
            return;
        };
        if draft.env_type == EnvType::Sandbox && system::sandbox_process_running().unwrap_or(false) {
            self.set_status("Stop the sandbox before deleting the profile.", true);
            return;
        }
        let answer = rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Warning)
            .set_title("Delete profile")
            .set_description(format!(
                "Delete profile \"{}\"? Its saved sandbox data will be removed. Hyper-V virtual machines on Windows are not deleted.",
                draft.name
            ))
            .set_buttons(rfd::MessageButtons::YesNo)
            .show();
        if answer != rfd::MessageDialogResult::Yes {
            return;
        }
        let Some(conn) = self.db.as_ref() else {
            return;
        };
        if let Err(err) = db::delete_environment(conn, draft.id) {
            self.set_status(format!("Could not delete profile: {err}"), true);
            return;
        }
        let mut status = "Profile deleted.".to_string();
        let mut error = false;
        if draft.env_type == EnvType::Sandbox {
            if let Err(err) = system::wipe_sandbox_data(draft.id) {
                status = format!("Profile deleted, but some saved data remains: {err}");
                error = true;
            }
        }
        if self.launched_sandbox_id == Some(draft.id) {
            self.launched_sandbox_id = None;
        }
        self.selected_id = None;
        self.draft = None;
        self.folders.clear();
        self.logs.clear();
        self.dirty = false;
        self.reload_list();
        self.set_status(status, error);
    }

    fn wipe_saved_data(&mut self) {
        if self.busy {
            return;
        }
        let Some(draft) = self.draft.clone() else {
            return;
        };
        if draft.env_type != EnvType::Sandbox {
            return;
        }
        if system::sandbox_process_running().unwrap_or(false) {
            self.set_status("Stop the sandbox before deleting saved data.", true);
            return;
        }
        let answer = rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Warning)
            .set_title("Delete saved data")
            .set_description(format!(
                "Delete Desktop, Documents, Downloads, the Chrome profile, and downloaded repos for \"{}\"? The profile settings stay.",
                draft.name
            ))
            .set_buttons(rfd::MessageButtons::YesNo)
            .show();
        if answer != rfd::MessageDialogResult::Yes {
            return;
        }
        self.busy = true;
        self.set_status("Deleting saved data...", false);
        let tx = self.tx.clone();
        thread::spawn(move || {
            let result = system::wipe_sandbox_data(draft.id);
            let _ = tx.send(WorkResult::Wiped { id: draft.id, result });
        });
    }

    fn add_folder(&mut self) {
        if self.busy || self.draft.as_ref().map(|d| d.env_type) != Some(EnvType::Sandbox) {
            return;
        }
        let Some(path) = rfd::FileDialog::new().set_title("Choose a shared folder").pick_folder() else {
            return;
        };
        let text = path.display().to_string();
        if self.folders.iter().any(|folder| folder.host_path.eq_ignore_ascii_case(&text)) {
            self.set_status("That folder is already in the list.", false);
            return;
        }
        let env_id = self.draft.as_ref().map(|d| d.id).unwrap_or(0);
        self.folders.push(SharedFolder {
            id: 0,
            env_id,
            host_path: text,
            read_only: true,
        });
        self.dirty = true;
    }

    fn header(&mut self, ctx: &egui::Context) {
        let colors = theme::palette(self.dark);
        egui::TopBottomPanel::top("header")
            .frame(theme::panel_frame(colors.surface))
            .show_separator_line(false)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(theme::title("Sandbox Manager"));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let theme_icon = if self.dark { icon::SUN } else { icon::MOON };
                        if theme::button(ui, theme_icon, ButtonKind::Secondary).clicked() {
                            self.dark = !self.dark;
                            theme::apply(ctx, self.dark);
                        }
                        let feature = match self.sandbox_feature {
                            Some(true) => "Sandbox on",
                            Some(false) => "Sandbox off",
                            None => "Checking sandbox...",
                        };
                        let feature_color = if self.sandbox_feature == Some(false) {
                            colors.danger
                        } else {
                            colors.muted
                        };
                        ui.label(egui::RichText::new(feature).size(theme::TEXT_SMALL).color(feature_color));
                    });
                });
                ui.add_space(theme::SPACE_4);
                ui.horizontal_wrapped(|ui| {
                    ui.add_enabled_ui(!self.busy && self.db.is_some(), |ui| {
                        ui.horizontal(|ui| {
                            if theme::button(ui, theme::icon_text(icon::PLUS, "New sandbox"), ButtonKind::Secondary).clicked() {
                                self.create_sandbox();
                            }
                            if theme::button(ui, theme::icon_text(icon::ARROWS_CLOCKWISE, "Sync Hyper-V"), ButtonKind::Secondary).clicked() {
                                self.sync_hyperv();
                            }
                        });
                    });
                    if self.sandbox_feature == Some(false) {
                        ui.add_enabled_ui(!self.busy, |ui| {
                            if theme::button(ui, theme::icon_text(icon::POWER, "Enable"), ButtonKind::Primary).clicked() {
                                self.enable_feature();
                            }
                        });
                    }
                });
                if !self.status.is_empty() {
                    let color = if self.status_error { colors.danger } else { colors.muted };
                    ui.label(egui::RichText::new(&self.status).size(theme::TEXT_SMALL).color(color));
                }
            });
    }

    fn sidebar(&mut self, ctx: &egui::Context) {
        let colors = theme::palette(self.dark);
        egui::SidePanel::left("list")
            .default_width(300.0)
            .min_width(240.0)
            .max_width(420.0)
            .resizable(true)
            .show_separator_line(false)
            .frame(theme::panel_frame(colors.bg))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(icon::MAGNIFYING_GLASS).color(colors.muted));
                    let width = ui.available_width();
                    ui.add(singleline(&mut self.search).hint_text("Search").desired_width(width));
                });
                ui.horizontal_wrapped(|ui| {
                    for (filter, label) in [
                        (KindFilter::All, "All"),
                        (KindFilter::Sandbox, "Sandbox"),
                        (KindFilter::HyperV, "Hyper-V"),
                    ] {
                        if ui.selectable_label(self.filter == filter, label).clicked() {
                            self.filter = filter;
                        }
                    }
                });
                ui.add_space(theme::SPACE_8);
                let ids = self.filtered_ids();
                if ids.is_empty() {
                    ui.label(theme::small(ui, "No profiles match."));
                    return;
                }
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    for id in ids {
                        let Some(env) = self.envs.iter().find(|env| env.id == id).cloned() else {
                            continue;
                        };
                        let running = self.is_running(&env);
                        let selected = self.selected_id == Some(env.id);
                        if env_card(ui, &env, running, selected).clicked() && !self.busy && self.selected_id != Some(env.id) {
                            if self.dirty {
                                self.set_status("Unsaved changes were discarded.", false);
                            }
                            self.load_detail(env.id);
                        }
                        ui.add_space(theme::SPACE_8);
                    }
                });
            });
    }

    fn detail(&mut self, ctx: &egui::Context) {
        let colors = theme::palette(self.dark);
        egui::CentralPanel::default()
            .frame(theme::panel_frame(colors.bg))
            .show(ctx, |ui| {
                if self.db.is_none() {
                    ui.label(
                        egui::RichText::new(self.db_error.as_deref().unwrap_or("Could not open the database"))
                            .color(colors.danger),
                    );
                    return;
                }
                if self.draft.is_none() {
                    ui.add_space(theme::SPACE_24);
                    ui.label(theme::small(ui, "Select a profile, or create a sandbox profile."));
                    return;
                }
                egui::TopBottomPanel::bottom("actions")
                    .frame(theme::panel_frame(colors.bg))
                    .show_separator_line(false)
                    .show_inside(ui, |ui| self.action_bar(ui));
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        self.card_general(ui);
                        ui.add_space(theme::SPACE_16);
                        self.card_security(ui);
                        ui.add_space(theme::SPACE_16);
                        self.card_folders(ui);
                        ui.add_space(theme::SPACE_16);
                        self.card_logs(ui);
                    });
            });
    }

    fn card_general(&mut self, ui: &mut egui::Ui) {
        let busy = self.busy;
        let mut changed = false;
        card(ui, "General", |ui| {
            let Some(draft) = self.draft.as_mut() else {
                return;
            };
            ui.add_enabled_ui(!busy, |ui| {
                labeled(ui, "Name", |ui| {
                    if ui.add(singleline(&mut draft.name)).changed() {
                        changed = true;
                    }
                });
                labeled(ui, "Description", |ui| {
                    if ui
                        .add(
                            egui::TextEdit::multiline(&mut draft.description)
                                .desired_rows(3)
                                .desired_width(f32::INFINITY),
                        )
                        .changed()
                    {
                        changed = true;
                    }
                });
                if draft.env_type == EnvType::Sandbox {
                    labeled(ui, "GitHub repo", |ui| {
                        if ui
                            .add(singleline(&mut draft.github_repo_url).hint_text("https://github.com/owner/repo"))
                            .changed()
                        {
                            changed = true;
                        }
                    });
                    ui.label(theme::small(
                        ui,
                        "The repo downloads only the first time. Later launches keep the folder that is already there.",
                    ));
                } else if let Some(vm) = &draft.hyperv_vm_name {
                    ui.label(format!("Hyper-V name: {vm}"));
                }
            });
            ui.add_space(theme::SPACE_8);
            ui.label(format!("Runs: {}", draft.run_count));
            ui.label(format!(
                "Last run: {}",
                draft.last_run_at.as_deref().unwrap_or("Never")
            ));
            ui.label(format!("Created: {}", draft.created_at));
            if draft.env_type == EnvType::Sandbox {
                ui.add_space(theme::SPACE_8);
                if let Ok(path) = system::persistent_data_dir(draft.id) {
                    ui.label(theme::small(ui, format!("Saved data: {}", path.display())));
                }
                ui.label(theme::small(
                    ui,
                    "Stopping the sandbox keeps the profile, Desktop, Documents, Downloads, and Chrome data. Only Delete saved data or Delete profile removes them.",
                ));
            }
        });
        if changed {
            self.dirty = true;
        }
    }

    fn card_security(&mut self, ui: &mut egui::Ui) {
        let busy = self.busy;
        let is_sandbox = self.draft.as_ref().map(|d| d.env_type) == Some(EnvType::Sandbox);
        let mut changed = false;
        card(ui, "Security and resources", |ui| {
            let Some(draft) = self.draft.as_mut() else {
                return;
            };
            if !is_sandbox {
                ui.label(format!("Virtual machine RAM: {} MB", draft.memory_mb));
                ui.label(theme::small(ui, "Sandbox options do not apply to Hyper-V."));
                return;
            }
            ui.add_enabled_ui(!busy, |ui| {
                ui.horizontal(|ui| {
                    ui.label("RAM");
                    if ui
                        .add(egui::Slider::new(&mut draft.memory_mb, 2048..=16384).step_by(512.0).suffix(" MB"))
                        .changed()
                    {
                        changed = true;
                    }
                });
                if ui
                    .checkbox(
                        &mut draft.isolate_lan,
                        "Isolate LAN (block 192.168.0.0/16, 10.0.0.0/8, 172.16.0.0/12)",
                    )
                    .changed()
                {
                    changed = true;
                }
                if ui.checkbox(&mut draft.disable_clipboard, "Disable clipboard").changed() {
                    changed = true;
                }
                if ui.checkbox(&mut draft.protected_client, "Enable Protected Client").changed() {
                    changed = true;
                }
                if ui.checkbox(&mut draft.disable_av, "Disable microphone and camera").changed() {
                    changed = true;
                }
                if ui.checkbox(&mut draft.vgpu_enabled, "Enable vGPU").changed() {
                    changed = true;
                }
                if ui.checkbox(&mut draft.auto_install_chrome, "Install Google Chrome automatically").changed() {
                    changed = true;
                }
            });
        });
        if changed {
            self.dirty = true;
        }
    }

    fn card_folders(&mut self, ui: &mut egui::Ui) {
        let busy = self.busy;
        let is_sandbox = self.draft.as_ref().map(|d| d.env_type) == Some(EnvType::Sandbox);
        let mut remove_at = None;
        let mut changed = false;
        card(ui, "Shared folders", |ui| {
            if !is_sandbox {
                ui.label(theme::small(ui, "Shared folders apply only to Windows Sandbox."));
                return;
            }
            ui.add_enabled_ui(!busy, |ui| {
                if theme::button(ui, theme::icon_text(icon::FOLDER_PLUS, "Add folder"), ButtonKind::Secondary).clicked() {
                    self.add_folder();
                }
            });
            if self.folders.is_empty() {
                ui.label(theme::small(ui, "No shared folders yet."));
                return;
            }
            for (index, folder) in self.folders.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(icon::FOLDER);
                    ui.label(&folder.host_path);
                    if ui.checkbox(&mut folder.read_only, "Read-only").changed() {
                        changed = true;
                    }
                    ui.add_enabled_ui(!busy, |ui| {
                        if theme::button(ui, icon::TRASH, ButtonKind::Danger).clicked() {
                            remove_at = Some(index);
                        }
                    });
                });
            }
        });
        if let Some(index) = remove_at {
            self.folders.remove(index);
            changed = true;
        }
        if changed {
            self.dirty = true;
        }
    }

    fn card_logs(&mut self, ui: &mut egui::Ui) {
        card(ui, "Activity", |ui| {
            if self.logs.is_empty() {
                ui.label(theme::small(ui, "No activity yet."));
                return;
            }
            for log in &self.logs {
                let action = match log.action.as_str() {
                    "start" => "Start",
                    "stop" => "Stop",
                    "wipe" => "Delete data",
                    other => other,
                };
                ui.label(theme::small(ui, format!("{}   {action}   {}", log.timestamp, log.details)));
            }
        });
    }

    fn action_bar(&mut self, ui: &mut egui::Ui) {
        let can = self.selected_id.is_some() && !self.busy;
        let is_sandbox = self.draft.as_ref().map(|draft| draft.env_type) == Some(EnvType::Sandbox);
        let save_label = if self.dirty {
            theme::icon_text(icon::FLOPPY_DISK, "Save *")
        } else {
            theme::icon_text(icon::FLOPPY_DISK, "Save")
        };
        ui.add_enabled_ui(can, |ui| {
            ui.horizontal_wrapped(|ui| {
                if theme::button(ui, theme::icon_text(icon::PLAY, "Start"), ButtonKind::Primary).clicked() {
                    self.start_selected();
                }
                if theme::button(ui, theme::icon_text(icon::STOP, "Stop"), ButtonKind::Secondary).clicked() {
                    self.stop_selected();
                }
                if theme::button(ui, save_label, ButtonKind::Secondary).clicked() {
                    if let Err(err) = self.save_draft() {
                        self.set_status(format!("Could not save: {err}"), true);
                    }
                }
                if is_sandbox
                    && theme::button(ui, theme::icon_text(icon::TRASH, "Delete saved data"), ButtonKind::Danger).clicked()
                {
                    self.wipe_saved_data();
                }
                if theme::button(ui, theme::icon_text(icon::TRASH, "Delete profile"), ButtonKind::DangerStrong).clicked() {
                    self.delete_selected();
                }
            });
        });
    }
}

impl eframe::App for SandboxApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.drain();
        self.header(ctx);
        self.sidebar(ctx);
        self.detail(ctx);
        self.kick_poll(ctx);
    }
}

fn card<R>(ui: &mut egui::Ui, title: &str, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    theme::card_frame(ui)
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.label(theme::section(title));
            ui.add_space(theme::SPACE_12);
            add(ui)
        })
        .inner
}

fn labeled(ui: &mut egui::Ui, label: &str, add: impl FnOnce(&mut egui::Ui)) {
    ui.label(theme::small(ui, label));
    ui.add_space(theme::SPACE_4);
    add(ui);
}

fn singleline(text: &mut String) -> egui::TextEdit<'_> {
    egui::TextEdit::singleline(text)
        .desired_width(f32::INFINITY)
        .return_key(None)
}

fn env_card(ui: &mut egui::Ui, env: &Environment, running: bool, selected: bool) -> egui::Response {
    let colors = theme::colors(ui);
    let id = ui.id().with(("profile", env.id));
    let selected_t = ui.ctx().animate_bool_with_time(id, selected, 0.15);
    let hovered = ui
        .ctx()
        .data(|data| data.get_temp::<bool>(id.with("hover")))
        .unwrap_or(false);
    let hover_t = ui.ctx().animate_bool_with_time(id.with("hover-anim"), hovered && !selected, 0.12);
    let fill = theme::mix(
        theme::mix(colors.surface, colors.line, hover_t),
        colors.accent_soft,
        selected_t,
    );
    let response = egui::Frame::none()
        .fill(fill)
        .rounding(egui::Rounding::same(theme::RADIUS))
        .inner_margin(egui::Margin::same(theme::SPACE_12))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(theme::body(&env.name).color(colors.text));
                    ui.label(theme::small(
                        ui,
                        format!("{}   {} MB", env.env_type.label(), env.memory_mb),
                    ));
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    status_badge(ui, running);
                });
            });
        })
        .response;
    let click = response.interact(egui::Sense::click());
    ui.ctx().data_mut(|data| data.insert_temp(id.with("hover"), click.hovered()));
    if click.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    click
}

fn status_badge(ui: &mut egui::Ui, running: bool) {
    let colors = theme::colors(ui);
    let (label, fill, foreground) = if running {
        ("Running", colors.accent_soft, colors.accent)
    } else {
        ("Stopped", colors.sunken, colors.muted)
    };
    egui::Frame::none()
        .fill(fill)
        .rounding(egui::Rounding::same(theme::RADIUS))
        .inner_margin(egui::Margin::symmetric(theme::SPACE_8, theme::SPACE_4))
        .show(ui, |ui| {
            ui.label(egui::RichText::new(label).size(theme::TEXT_SMALL).color(foreground));
        });
}
