#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod fault;
mod launch;
mod probe;
mod shop;
#[cfg_attr(not(windows), allow(dead_code))]
mod steam;
mod token;
mod vault;
mod vdf;

use std::collections::HashMap;
use std::sync::Mutex;

use fault::{Fault, Outcome};
use launch::LaunchGate;
use serde::Serialize;
use tauri::{Manager, State};
use tokio::sync::Semaphore;
use vault::{Entry, Prefs, Report, View};

struct Ledger {
    entries: Mutex<Vec<Entry>>,
    reports: Mutex<HashMap<String, Report>>,
    prefs: Mutex<Prefs>,
    servers: probe::Servers,
    deep_permit: Semaphore,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Roster {
    entries: Vec<View>,
    reports: Vec<Report>,
    active: Option<String>,
    elevated: bool,
    keyed: bool,
}

fn find_entry(entries: &[Entry], sid: &str) -> Outcome<Entry> {
    let sid: u64 = sid.parse().map_err(|_| Fault::Missing)?;
    entries
        .iter()
        .find(|e| e.sid == sid)
        .cloned()
        .ok_or(Fault::Missing)
}

#[tauri::command]
fn roster(state: State<Ledger>) -> Roster {
    let entries = state.entries.lock().unwrap();
    let reports = state.reports.lock().unwrap();
    let prefs = state.prefs.lock().unwrap();
    Roster {
        entries: entries.iter().map(Entry::view).collect(),
        reports: reports.values().cloned().collect(),
        active: steam::active_login(),
        elevated: steam::elevated(),
        keyed: !prefs.api_key.trim().is_empty(),
    }
}

#[tauri::command]
fn enroll(line: String, state: State<Ledger>) -> Result<View, String> {
    let (login, raw) = token::split_line(&line)?;
    let claims = token::parse(&raw)?;
    if !claims.steam_client() {
        return Err(Fault::Token("That token isn't a Steam client login token.").into());
    }
    let mut entries = state.entries.lock().unwrap();
    let view = match entries.iter_mut().find(|e| e.sid == claims.sid) {
        Some(existing) => {
            existing.login = login;
            existing.token = raw;
            existing.view()
        }
        None => {
            let entry = Entry {
                login,
                token: raw,
                sid: claims.sid,
                added: vault::now(),
                warranty: None,
                no_warranty: false,
            };
            let view = entry.view();
            entries.push(entry);
            view
        }
    };
    vault::save_entries(&entries)?;
    Ok(view)
}

#[tauri::command]
fn dismiss(sid: String, state: State<Ledger>) -> Result<(), String> {
    let mut entries = state.entries.lock().unwrap();
    entries.retain(|e| e.sid.to_string() != sid);
    vault::save_entries(&entries)?;
    let mut reports = state.reports.lock().unwrap();
    reports.remove(&sid);
    let _ = vault::save_reports(&reports);
    Ok(())
}

#[tauri::command]
fn purge(state: State<Ledger>) -> Result<(), String> {
    let mut entries = state.entries.lock().unwrap();
    entries.clear();
    vault::save_entries(&entries)?;
    let mut reports = state.reports.lock().unwrap();
    reports.clear();
    let _ = vault::save_reports(&reports);
    Ok(())
}

#[tauri::command]
fn export_line(sid: String, state: State<Ledger>) -> Result<String, String> {
    let entries = state.entries.lock().unwrap();
    Ok(find_entry(&entries, &sid)?.line())
}

#[tauri::command]
fn save_key(key: String, state: State<Ledger>) -> Result<bool, String> {
    let mut prefs = state.prefs.lock().unwrap();
    prefs.api_key = key.trim().to_string();
    vault::save_prefs(&prefs)?;
    Ok(!prefs.api_key.is_empty())
}

#[tauri::command]
async fn sign_in(sid: String, state: State<'_, Ledger>) -> Result<String, String> {
    let entry = {
        let entries = state.entries.lock().unwrap();
        find_entry(&entries, &sid)?
    };
    tauri::async_runtime::spawn_blocking(move || steam::sign_in(&entry))
        .await
        .map_err(|_| Fault::Busy.to_string())?
        .map_err(String::from)
}

#[tauri::command]
async fn sign_out() -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(steam::sign_out)
        .await
        .map_err(|_| Fault::Busy.to_string())?
        .map_err(String::from)
}

#[tauri::command]
async fn wipe_steam() -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(steam::wipe)
        .await
        .map_err(|_| Fault::Busy.to_string())?
        .map_err(String::from)
}

#[tauri::command]
fn active_login() -> Option<String> {
    steam::active_login()
}

#[tauri::command]
fn elevate() {
    if steam::relaunch_elevated() {
        std::process::exit(0);
    }
}

#[tauri::command]
async fn probe_public(sid: String, state: State<'_, Ledger>) -> Result<Report, String> {
    let sid_value: u64 = sid.parse().map_err(|_| Fault::Missing.to_string())?;
    let key = state.prefs.lock().unwrap().api_key.clone();
    let profile = tauri::async_runtime::spawn_blocking(move || probe::profile(sid_value))
        .await
        .ok()
        .flatten();
    let level = if key.is_empty() {
        None
    } else {
        let k = key.clone();
        tauri::async_runtime::spawn_blocking(move || probe::level(&k, sid_value))
            .await
            .ok()
            .flatten()
    };
    let bans = if key.is_empty() {
        None
    } else {
        let k = key.clone();
        tauri::async_runtime::spawn_blocking(move || probe::bans(&k, sid_value))
            .await
            .ok()
            .flatten()
    };
    let mut reports = state.reports.lock().unwrap();
    let report = reports.entry(sid.clone()).or_default();
    report.sid = sid.clone();
    if let Some(p) = profile {
        report.persona = p.persona;
        report.avatar = p.avatar;
        report.presence = p.presence;
        report.hidden_profile = p.hidden;
        report.game = p.game;
        report.profile_at = Some(vault::now());
    }
    if let Some(l) = level {
        report.level = Some(l);
    }
    if let Some(b) = bans {
        report.vac = Some(b.vac);
        report.vac_count = Some(b.vac_count);
        report.game_bans = Some(b.game_bans);
    }
    let out = report.clone();
    let _ = vault::save_reports(&reports);
    Ok(out)
}

#[tauri::command]
async fn probe_deep(sid: String, state: State<'_, Ledger>) -> Result<Report, String> {
    let raw = {
        let entries = state.entries.lock().unwrap();
        find_entry(&entries, &sid)?.token
    };
    let _permit = state
        .deep_permit
        .acquire()
        .await
        .map_err(|_| Fault::Busy.to_string())?;
    let list = probe::servers(&state.servers)
        .await
        .ok_or(Fault::Net.to_string())?;
    let (verdict, found, _) = probe::vitality(list, &raw).await;
    let mut reports = state.reports.lock().unwrap();
    let report = reports.entry(sid.clone()).or_default();
    report.sid = sid.clone();
    report.verdict = Some(
        match verdict {
            probe::Verdict::Live => "live",
            probe::Verdict::Dead => "dead",
            probe::Verdict::Unclear => "unclear",
        }
        .to_string(),
    );
    if let Some(f) = found {
        report.premier = f.premier.or(report.premier);
        report.wins = f.wins.or(report.wins);
        report.wingman = f.wingman.or(report.wingman);
        report.cooldown = f.cooldown;
    }
    report.deep_at = Some(vault::now());
    let out = report.clone();
    let _ = vault::save_reports(&reports);
    Ok(out)
}

#[tauri::command]
async fn probe_inventory(sid: String, state: State<'_, Ledger>) -> Result<f64, String> {
    let sid_value: u64 = sid.parse().map_err(|_| Fault::Missing.to_string())?;
    let value = tauri::async_runtime::spawn_blocking(move || probe::inventory(sid_value))
        .await
        .map_err(|_| Fault::Busy.to_string())?
        .ok_or("Can't check the inventory right now. It may be private, or try again later.")?;
    let mut reports = state.reports.lock().unwrap();
    let report = reports.entry(sid.clone()).or_default();
    report.sid = sid.clone();
    report.inv_value = Some(value);
    report.inv_at = Some(vault::now());
    let _ = vault::save_reports(&reports);
    Ok(value)
}

#[tauri::command]
async fn warranty(sid: String, state: State<'_, Ledger>) -> Result<Option<shop::Warranty>, String> {
    let entry = {
        let entries = state.entries.lock().unwrap();
        find_entry(&entries, &sid)?
    };
    let info =
        tauri::async_runtime::spawn_blocking(move || shop::warranty(&entry.login, &entry.token))
            .await
            .map_err(|_| Fault::Busy.to_string())?;
    let Some(info) = info else { return Ok(None) };
    let mut entries = state.entries.lock().unwrap();
    if let Some(stored) = entries.iter_mut().find(|e| e.sid == entry.sid) {
        stored.warranty = info.ends;
        stored.no_warranty = info.none;
    }
    let _ = vault::save_entries(&entries);
    Ok(Some(info))
}

#[tauri::command]
async fn release_info() -> Option<shop::Release> {
    tauri::async_runtime::spawn_blocking(shop::release)
        .await
        .ok()
        .flatten()
}

#[cfg(windows)]
#[tauri::command]
fn open_link(url: String) {
    use windows_sys::core::w;
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    if !url.starts_with("https://") {
        return;
    }
    let wide: Vec<u16> = url.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            w!("open"),
            wide.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };
}

#[cfg(not(windows))]
#[tauri::command]
fn open_link(_url: String) {}

#[cfg(windows)]
fn open_client() -> Result<(), &'static str> {
    use std::ptr::{null, null_mut};
    use windows_sys::core::w;
    use windows_sys::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};

    let result = unsafe {
        ShellExecuteW(
            null_mut(),
            w!("open"),
            w!("steam://open/main"),
            null(),
            null(),
            SW_SHOWNORMAL,
        )
    };
    match result as isize {
        2 | 3 | 31 => Err("Steam wasn't found. Install the Steam client and try again."),
        5 => Err("Windows denied access. Check that you can open Steam from Start."),
        ..=32 => Err("Windows couldn't open Steam. Try opening it from Start."),
        _ => Ok(()),
    }
}

#[cfg(not(windows))]
fn open_client() -> Result<(), &'static str> {
    Err("Opening Steam requires the Windows app.")
}

#[tauri::command]
async fn open_steam(app: tauri::AppHandle) -> Result<(), &'static str> {
    tauri::async_runtime::spawn_blocking(move || app.state::<LaunchGate>().run(open_client))
        .await
        .map_err(|_| "The launch was interrupted. Please try again.")?
}

fn main() {
    #[cfg(windows)]
    if std::env::var_os("GITHUB_ACTIONS").is_none()
        && !steam::elevated()
        && steam::relaunch_elevated()
    {
        return;
    }
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.show();
                let _ = window.set_focus();
            }
        }))
        .manage(LaunchGate::default())
        .manage(Ledger {
            entries: Mutex::new(vault::load_entries()),
            reports: Mutex::new(vault::load_reports()),
            prefs: Mutex::new(vault::load_prefs()),
            servers: probe::Servers::new(),
            deep_permit: Semaphore::new(1),
        })
        .invoke_handler(tauri::generate_handler![
            roster,
            enroll,
            dismiss,
            purge,
            export_line,
            save_key,
            sign_in,
            sign_out,
            wipe_steam,
            active_login,
            elevate,
            probe_public,
            probe_deep,
            probe_inventory,
            warranty,
            release_info,
            open_link,
            open_steam
        ])
        .run(tauri::generate_context!())
        .expect("could not start NFA Loader");
}
