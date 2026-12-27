use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::fault::{Fault, Outcome};

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Entry {
    pub login: String,
    pub token: String,
    pub sid: u64,
    #[serde(default = "now")]
    pub added: u64,
    #[serde(default)]
    pub warranty: Option<u64>,
    #[serde(default)]
    pub no_warranty: bool,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct View {
    pub login: String,
    pub sid: String,
    pub added: u64,
    pub expires: Option<u64>,
    pub warranty: Option<u64>,
    pub no_warranty: bool,
}

impl Entry {
    pub fn view(&self) -> View {
        View {
            login: self.login.clone(),
            sid: self.sid.to_string(),
            added: self.added,
            expires: crate::token::parse(&self.token)
                .ok()
                .map(|claims| claims.expires),
            warranty: self.warranty,
            no_warranty: self.no_warranty,
        }
    }

    pub fn line(&self) -> String {
        format!("{}----{}", self.login, self.token)
    }
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Report {
    pub sid: String,
    pub verdict: Option<String>,
    pub persona: Option<String>,
    pub avatar: Option<String>,
    pub presence: u8,
    pub hidden_profile: bool,
    pub game: Option<String>,
    pub premier: Option<i64>,
    pub wins: Option<i64>,
    pub wingman: Option<i64>,
    pub cooldown: Option<i64>,
    pub vac: Option<bool>,
    pub vac_count: Option<u32>,
    pub game_bans: Option<u32>,
    pub level: Option<u32>,
    pub inv_value: Option<f64>,
    pub profile_at: Option<u64>,
    pub deep_at: Option<u64>,
    pub inv_at: Option<u64>,
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Prefs {
    #[serde(default)]
    pub api_key: String,
}

pub fn dir() -> PathBuf {
    let base = std::env::var("APPDATA")
        .map(PathBuf::from)
        .or_else(|_| std::env::var("HOME").map(|home| PathBuf::from(home).join(".config")))
        .unwrap_or_else(|_| PathBuf::from("."));
    base.join("shefu223-launcher")
}

fn read_json<T: for<'de> Deserialize<'de> + Default>(name: &str) -> T {
    fs::read_to_string(dir().join(name))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

fn write_json<T: Serialize>(name: &str, value: &T) -> Outcome<()> {
    let home = dir();
    fs::create_dir_all(&home).map_err(|_| Fault::Store)?;
    let text = serde_json::to_string_pretty(value).map_err(|_| Fault::Store)?;
    let final_path = home.join(name);
    let staging = home.join(format!("{name}.new"));
    fs::write(&staging, text).map_err(|_| Fault::Store)?;
    fs::rename(&staging, &final_path).map_err(|_| Fault::Store)
}

pub fn load_entries() -> Vec<Entry> {
    read_json("roster.json")
}

pub fn save_entries(entries: &[Entry]) -> Outcome<()> {
    write_json("roster.json", &entries)
}

pub fn load_reports() -> HashMap<String, Report> {
    read_json("checks.json")
}

pub fn save_reports(reports: &HashMap<String, Report>) -> Outcome<()> {
    write_json("checks.json", reports)
}

pub fn load_prefs() -> Prefs {
    read_json("prefs.json")
}

pub fn save_prefs(prefs: &Prefs) -> Outcome<()> {
    write_json("prefs.json", prefs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn views_hide_the_token() {
        let entry = Entry {
            login: "someone".into(),
            token: "eyJhbGciOiJFZERTQSJ9.eyJpc3MiOiJzdGVhbSIsInN1YiI6Ijc2NTYxMTk4MDAwMDAwMDAxIiwiYXVkIjpbImNsaWVudCJdLCJleHAiOjQxMDI0NDQ4MDB9.c2ln".into(),
            sid: 76561198000000001,
            added: 10,
            warranty: None,
            no_warranty: false,
        };
        let view = entry.view();
        assert_eq!(view.sid, "76561198000000001");
        assert_eq!(view.expires, Some(4102444800));
        let json = serde_json::to_string(&view).unwrap();
        assert!(!json.contains("eyJ"));
        assert_eq!(entry.line(), format!("someone----{}", entry.token));
    }

    #[test]
    fn reports_survive_a_round_trip() {
        let report = Report {
            sid: "76561198000000001".into(),
            premier: Some(15000),
            verdict: Some("live".into()),
            ..Default::default()
        };
        let text = serde_json::to_string(&report).unwrap();
        let back: Report = serde_json::from_str(&text).unwrap();
        assert_eq!(back.premier, Some(15000));
        assert_eq!(back.verdict.as_deref(), Some("live"));
        assert!(text.contains("premier"));
    }
}
