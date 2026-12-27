use std::collections::HashMap;
use std::time::Duration;

use serde::Serialize;
use steam_vent::auth::RefreshToken;
use steam_vent::{Connection, ConnectionError, ConnectionTrait, EResult, LoginError, ServerList};
use steam_vent_proto::steammessages_auth_steamclient::CAuthentication_AccessToken_GenerateForApp_Request;

pub const FOREVER: i64 = 2_000_000_000;

#[derive(Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Verdict {
    Live,
    Dead,
    Unclear,
}

#[derive(Default, Clone)]
pub struct Found {
    pub premier: Option<i64>,
    pub wins: Option<i64>,
    pub wingman: Option<i64>,
    pub cooldown: Option<i64>,
}

pub type Servers = tokio::sync::OnceCell<ServerList>;

pub async fn servers(cell: &Servers) -> Option<&ServerList> {
    cell.get_or_try_init(|| async { ServerList::discover().await })
        .await
        .ok()
}

fn rejected(error: &ConnectionError) -> bool {
    let ConnectionError::LoginError(login) = error else {
        return false;
    };
    match login {
        LoginError::AccessToken(_)
        | LoginError::InvalidCredentials
        | LoginError::UnavailableAccount
        | LoginError::InvalidSteamId => true,
        LoginError::Unknown(result) => matches!(
            result,
            EResult::Expired | EResult::Revoked | EResult::InvalidPassword | EResult::AccessDenied
        ),
        _ => false,
    }
}

async fn mint(conn: &Connection, raw: &str, sid: u64) -> Option<String> {
    let request = CAuthentication_AccessToken_GenerateForApp_Request {
        refresh_token: Some(raw.to_string()),
        steamid: Some(sid),
        renewal_type: None,
        ..Default::default()
    };
    let reply = conn.service_method(request).await.ok()?;
    if reply
        .refresh_token
        .as_deref()
        .is_some_and(|t| !t.is_empty())
    {
        return None;
    }
    reply.access_token.filter(|t| !t.is_empty())
}

pub async fn vitality(list: &ServerList, raw: &str) -> (Verdict, Option<Found>, Option<u64>) {
    let Ok(token) = RefreshToken::new(raw.to_string()) else {
        return (Verdict::Dead, None, None);
    };
    for _ in 0..3 {
        match Connection::login_with_refresh_token(list, &token).await {
            Ok(conn) => {
                let sid: u64 = conn.steam_id().into();
                let access = mint(&conn, raw, sid).await;
                drop(conn);
                let found = match access {
                    Some(ticket) => tokio::task::spawn_blocking(move || scrape(sid, &ticket))
                        .await
                        .ok()
                        .flatten(),
                    None => None,
                };
                return (Verdict::Live, found, Some(sid));
            }
            Err(error) if rejected(&error) => return (Verdict::Dead, None, None),
            Err(_) => continue,
        }
    }
    (Verdict::Unclear, None, None)
}

fn http(seconds: u64) -> Option<reqwest::blocking::Client> {
    reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(seconds))
        .build()
        .ok()
}

fn scrape(sid: u64, access: &str) -> Option<Found> {
    let cookie = urlencoding::encode(&format!("{sid}||{access}")).into_owned();
    let reply = http(20)?
        .get(format!(
            "https://steamcommunity.com/profiles/{sid}/gcpd/730?tab=matchmaking&l=english"
        ))
        .header("Cookie", format!("steamLoginSecure={cookie}"))
        .header("User-Agent", "Mozilla/5.0")
        .send()
        .ok()?;
    if !reply.status().is_success() {
        return None;
    }
    let html = reply.text().ok()?;
    if html.contains("g_steamID = false") || html.contains("<title>Sign In") {
        return None;
    }
    if !html.contains("generic_kv_table") && !html.contains("Personal Game Data") {
        return None;
    }
    Some(read_matchmaking(tables(&html)))
}

fn tag_at(lower: &str, from: usize, name: &str) -> Option<usize> {
    let mut cursor = from;
    while let Some(hit) = lower[cursor..].find(name) {
        let at = cursor + hit;
        let after = lower[at + name.len()..].chars().next();
        if matches!(after, None | Some(' ' | '\t' | '\r' | '\n' | '>' | '/')) {
            return Some(at);
        }
        cursor = at + name.len();
    }
    None
}

fn tables(html: &str) -> Vec<Vec<Vec<String>>> {
    let lower = html.to_lowercase();
    let mut out = Vec::new();
    let mut cursor = 0;
    while let Some(start) = tag_at(&lower, cursor, "<table") {
        let Some(tag_end) = lower[start..].find('>').map(|i| start + i) else {
            break;
        };
        cursor = tag_end + 1;
        if !lower[start..tag_end].contains("generic_kv_table") {
            continue;
        }
        let Some(close) = lower[cursor..].find("</table>").map(|i| cursor + i) else {
            break;
        };
        out.push(rows(&html[cursor..close]));
        cursor = close + "</table>".len();
    }
    out
}

fn rows(body: &str) -> Vec<Vec<String>> {
    let lower = body.to_lowercase();
    let mut out = Vec::new();
    let mut cursor = 0;
    while let Some(start) = tag_at(&lower, cursor, "<tr") {
        let Some(tag_end) = lower[start..].find('>').map(|i| start + i) else {
            break;
        };
        cursor = tag_end + 1;
        let Some(close) = lower[cursor..].find("</tr>").map(|i| cursor + i) else {
            break;
        };
        let cells = cells(&body[cursor..close]);
        if cells.iter().any(|c| !c.is_empty()) {
            out.push(cells);
        }
        cursor = close + "</tr>".len();
    }
    out
}

fn cells(row: &str) -> Vec<String> {
    let lower = row.to_lowercase();
    let mut out = Vec::new();
    let mut cursor = 0;
    loop {
        let td = tag_at(&lower, cursor, "<td");
        let th = tag_at(&lower, cursor, "<th");
        let (start, closer) = match (td, th) {
            (Some(a), Some(b)) if a <= b => (a, "</td>"),
            (Some(a), None) => (a, "</td>"),
            (_, Some(b)) => (b, "</th>"),
            (None, None) => break,
        };
        let Some(tag_end) = lower[start..].find('>').map(|i| start + i) else {
            break;
        };
        let Some(close) = lower[tag_end + 1..].find(closer).map(|i| tag_end + 1 + i) else {
            break;
        };
        let text = plain(&row[tag_end + 1..close]);
        cursor = close + closer.len();
        out.push(text);
    }
    out
}

fn plain(fragment: &str) -> String {
    let mut out = String::new();
    let mut chars = fragment.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '<' => {
                for inner in chars.by_ref() {
                    if inner == '>' {
                        break;
                    }
                }
            }
            '&' => {
                let mut entity = String::new();
                while let Some(&inner) = chars.peek() {
                    chars.next();
                    if inner == ';' {
                        break;
                    }
                    entity.push(inner);
                    if entity.len() > 8 {
                        break;
                    }
                }
                match entity.as_str() {
                    "amp" => out.push('&'),
                    "lt" => out.push('<'),
                    "gt" => out.push('>'),
                    "quot" => out.push('"'),
                    "#39" => out.push('\''),
                    "nbsp" => out.push(' '),
                    _ => {
                        out.push('&');
                        out.push_str(&entity);
                    }
                }
            }
            '\n' | '\r' | '\t' => {}
            other => out.push(other),
        }
    }
    out.trim().to_string()
}

fn number(text: &str) -> Option<i64> {
    let cleaned: String = text.chars().filter(|c| !matches!(c, ',' | ' ')).collect();
    let mut digits = String::new();
    for (i, c) in cleaned.char_indices() {
        if i == 0 && matches!(c, '+' | '-') {
            digits.push(c);
        } else if c.is_ascii_digit() {
            digits.push(c);
        } else {
            break;
        }
    }
    digits.parse().ok()
}

fn epoch(year: i64, month: i64, day: i64, hour: i64, minute: i64, second: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = if year >= 0 { year } else { year - 399 } / 400;
    let year_of_era = year - era * 400;
    let month_prime = (month + 9) % 12;
    let day_of_year = (153 * month_prime + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    let days = era * 146097 + day_of_era - 719468;
    days * 86400 + hour * 3600 + minute * 60 + second
}

fn stamp(text: &str) -> Option<i64> {
    let bytes = text.as_bytes();
    let digit_run = |at: usize, len: usize| -> Option<i64> {
        if at + len > bytes.len() || !bytes[at..at + len].iter().all(u8::is_ascii_digit) {
            return None;
        }
        text[at..at + len].parse().ok()
    };
    for i in 0..bytes.len().saturating_sub(18) {
        if bytes.get(i + 4) != Some(&b'-') || bytes.get(i + 7) != Some(&b'-') {
            continue;
        }
        let (Some(y), Some(m), Some(d)) =
            (digit_run(i, 4), digit_run(i + 5, 2), digit_run(i + 8, 2))
        else {
            continue;
        };
        let clock = i + 10;
        let gap = bytes[clock..]
            .iter()
            .position(|b| !b.is_ascii_whitespace())
            .map(|p| clock + p)?;
        if bytes.get(gap + 2) != Some(&b':') || bytes.get(gap + 5) != Some(&b':') {
            continue;
        }
        let (Some(hh), Some(mm), Some(ss)) = (
            digit_run(gap, 2),
            digit_run(gap + 3, 2),
            digit_run(gap + 6, 2),
        ) else {
            continue;
        };
        if !(1..=12).contains(&m) || !(1..=31).contains(&d) || hh > 23 || mm > 59 || ss > 59 {
            continue;
        }
        return Some(epoch(y, m, d, hh, mm, ss));
    }
    None
}

fn has(hay: &str, needle: &str) -> bool {
    hay.to_lowercase().contains(&needle.to_lowercase())
}

fn read_matchmaking(tables: Vec<Vec<Vec<String>>>) -> Found {
    let mut found = Found::default();
    let mut cooldown: i64 = 0;
    let now = crate::vault::now() as i64;
    for table in tables {
        if table.len() < 2 || table[0].is_empty() {
            continue;
        }
        let header = &table[0];
        if has(&header[0], "Cooldown") {
            for row in &table[1..] {
                if row.is_empty() {
                    continue;
                }
                match stamp(&row[0]) {
                    Some(ts) => {
                        if cooldown != FOREVER && ts > now && (cooldown == 0 || ts < cooldown) {
                            cooldown = ts;
                        }
                    }
                    None => {
                        if row.len() > 1 && number(&row[1]).unwrap_or(0) >= 1 {
                            cooldown = FOREVER;
                        }
                    }
                }
            }
            continue;
        }
        if has(&header[0], "Matchmaking Mode") {
            if header.iter().any(|cell| {
                ["Map", "Mappa", "Mapa", "Carte", "Karte"]
                    .iter()
                    .any(|name| has(cell, name))
            }) {
                continue;
            }
            let skill_col = header
                .iter()
                .position(|cell| has(cell, "Skill"))
                .unwrap_or(4);
            let wins_col = header
                .iter()
                .position(|cell| has(cell, "Wins"))
                .unwrap_or(1);
            for row in &table[1..] {
                if row.is_empty() {
                    continue;
                }
                let skill = row
                    .get(skill_col)
                    .and_then(|cell| number(cell))
                    .unwrap_or(-1);
                let wins = row
                    .get(wins_col)
                    .and_then(|cell| number(cell))
                    .unwrap_or(-1);
                if has(&row[0], "Premier") {
                    if skill > 0 {
                        found.premier = Some(skill);
                    }
                    if wins >= 0 {
                        found.wins = Some(wins);
                    }
                } else if has(&row[0], "Wingman") && skill > 0 {
                    found.wingman = Some(skill);
                }
            }
        }
    }
    if cooldown > 0 {
        found.cooldown = Some(cooldown);
    }
    found
}

#[derive(Clone, Default)]
pub struct Profile {
    pub persona: Option<String>,
    pub avatar: Option<String>,
    pub presence: u8,
    pub hidden: bool,
    pub game: Option<String>,
}

fn field(body: &str, tag: &str) -> Option<String> {
    let lower = body.to_lowercase();
    let tag = tag.to_lowercase();
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let start = lower.find(&open)? + open.len();
    let end = start + lower[start..].find(&close)?;
    let raw = body[start..end].trim();
    let raw = raw
        .strip_prefix("<![CDATA[")
        .and_then(|r| r.strip_suffix("]]>"))
        .unwrap_or(raw);
    let text = raw.trim();
    if text.is_empty() {
        None
    } else {
        Some(text.to_string())
    }
}

pub fn profile(sid: u64) -> Option<Profile> {
    let reply = http(10)?
        .get(format!("https://steamcommunity.com/profiles/{sid}/?xml=1"))
        .header("User-Agent", "Mozilla/5.0")
        .send()
        .ok()?;
    if !reply.status().is_success() {
        return None;
    }
    let body = reply.text().ok()?;
    let mut info = Profile {
        persona: field(&body, "steamID"),
        avatar: field(&body, "avatarFull"),
        ..Default::default()
    };
    if field(&body, "privacyState").as_deref() != Some("public") {
        info.hidden = true;
        return Some(info);
    }
    match field(&body, "onlineState").as_deref() {
        Some("in-game") => {
            info.presence = 6;
            info.game = field(&body, "stateMessage");
        }
        Some("online") => info.presence = 1,
        _ => {}
    }
    Some(info)
}

#[derive(Clone, Copy, Default)]
pub struct Bans {
    pub vac: bool,
    pub vac_count: u32,
    pub game_bans: u32,
}

pub fn bans(key: &str, sid: u64) -> Option<Bans> {
    if key.is_empty() {
        return None;
    }
    let reply = http(10)?
        .get(format!(
            "https://api.steampowered.com/ISteamUser/GetPlayerBans/v1/?key={key}&steamids={sid}"
        ))
        .send()
        .ok()?;
    let json: serde_json::Value = reply.json().ok()?;
    let player = json.get("players")?.as_array()?.first()?;
    Some(Bans {
        vac: player
            .get("VACBanned")
            .and_then(|v| v.as_bool())
            .unwrap_or(false),
        vac_count: player
            .get("NumberOfVACBans")
            .and_then(|v| v.as_u64())
            .unwrap_or(0) as u32,
        game_bans: player
            .get("NumberOfGameBans")
            .and_then(|v| v.as_u64())
            .unwrap_or(0) as u32,
    })
}

pub fn level(key: &str, sid: u64) -> Option<u32> {
    if key.is_empty() {
        return None;
    }
    let reply = http(10)?
        .get(format!(
            "https://api.steampowered.com/IPlayerService/GetSteamLevel/v1/?key={key}&steamid={sid}"
        ))
        .send()
        .ok()?;
    let json: serde_json::Value = reply.json().ok()?;
    json.get("response")?
        .get("player_level")?
        .as_u64()
        .map(|v| v as u32)
}

pub fn inventory(sid: u64) -> Option<f64> {
    let client = http(15)?;
    let reply = client
        .get(format!(
            "https://steamcommunity.com/inventory/{sid}/730/2?l=english&count=2000"
        ))
        .header("User-Agent", "Mozilla/5.0")
        .header(
            "Referer",
            format!("https://steamcommunity.com/profiles/{sid}/inventory"),
        )
        .send()
        .ok()?;
    if !reply.status().is_success() {
        return None;
    }
    let json: serde_json::Value = reply.json().ok()?;
    let mut counts: HashMap<String, u32> = HashMap::new();
    for item in json.get("descriptions")?.as_array()? {
        if item.get("marketable").and_then(|v| v.as_u64()).unwrap_or(0) == 0 {
            continue;
        }
        if let Some(name) = item
            .get("market_hash_name")
            .and_then(|v| v.as_str())
            .filter(|n| !n.is_empty())
        {
            *counts.entry(name.to_string()).or_insert(0) += 1;
        }
    }
    if counts.is_empty() {
        return Some(0.0);
    }
    let mut names: Vec<(String, u32)> = counts.into_iter().collect();
    names.sort();
    let mut total = 0.0;
    for (name, count) in names.iter().take(80) {
        if let Some(price) = market_price(&client, name) {
            total += price * *count as f64;
        }
        std::thread::sleep(Duration::from_millis(120));
    }
    Some((total * 100.0).round() / 100.0)
}

fn market_price(client: &reqwest::blocking::Client, name: &str) -> Option<f64> {
    let reply = client
        .get("https://steamcommunity.com/market/priceoverview/")
        .query(&[
            ("appid", "730"),
            ("currency", "1"),
            ("market_hash_name", name),
        ])
        .header("User-Agent", "Mozilla/5.0")
        .send()
        .ok()?;
    let json: serde_json::Value = reply.json().ok()?;
    if !json
        .get("success")
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
    {
        return None;
    }
    let raw = json
        .get("median_price")
        .or_else(|| json.get("lowest_price"))?
        .as_str()?;
    let digits: String = raw
        .chars()
        .filter(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    digits.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    const GC_PAGE: &str = r#"<html><body>
<table class="generic_kv_table"><tr><th>Matchmaking Mode</th><th>Wins</th><th>Rank</th><th>Rating</th><th>Skill</th></tr>
<tr><td>Premier</td><td>42</td><td></td><td>18,450</td><td>18450</td></tr>
<tr><td>Wingman</td><td>7</td><td>12</td><td></td><td>12</td></tr>
<tr><td>Competitive</td><td>3</td><td></td><td></td><td></td></tr></table>
<table class="generic_kv_table"><tr><th>Cooldown</th><th>Reason</th></tr>
<tr><td>2031-04-05 06:07:08</td><td>Abandon</td></tr></table>
<table class="generic_kv_table"><tr><th>Matchmaking Mode</th><th>Map</th><th>Wins</th></tr>
<tr><td>Premier</td><td>de_dust2</td><td>9</td></tr></table>
</body></html>"#;

    #[test]
    fn reads_premier_wingman_and_cooldown() {
        let found = read_matchmaking(tables(GC_PAGE));
        assert_eq!(found.premier, Some(18450));
        assert_eq!(found.wins, Some(42));
        assert_eq!(found.wingman, Some(12));
        assert_eq!(found.cooldown, Some(epoch(2031, 4, 5, 6, 7, 8)));
    }

    #[test]
    fn permanent_cooldown_wins() {
        let page = GC_PAGE.replace(
            "<td>2031-04-05 06:07:08</td><td>Abandon</td>",
            "<td>Permanent</td><td>1</td>",
        );
        let found = read_matchmaking(tables(&page));
        assert_eq!(found.cooldown, Some(FOREVER));
    }

    #[test]
    fn ignores_map_tables_and_other_tables() {
        let page = "<table class=\"other\"><tr><td>Premier</td><td>99999</td></tr></table>";
        let found = read_matchmaking(tables(page));
        assert_eq!(found.premier, None);
        assert!(tables(page).is_empty());
    }

    #[test]
    fn cells_strip_markup_and_entities() {
        let row = "<tr><td><b>Premier</b></td><td>18,450</td><td>&amp; more</td><td>  </td></tr>";
        assert_eq!(cells(row), vec!["Premier", "18,450", "& more", ""]);
    }

    #[test]
    fn empty_cells_keep_their_column() {
        let found = read_matchmaking(tables(GC_PAGE));
        assert_eq!(found.premier, Some(18450));
        let shifted = GC_PAGE.replace("<td>18,450</td><td>18450</td>", "<td></td><td>18450</td>");
        let found = read_matchmaking(tables(&shifted));
        assert_eq!(found.premier, Some(18450));
    }

    #[test]
    fn thead_does_not_pose_as_a_cell() {
        let body = "<thead><tr><th>Matchmaking Mode</th><th>Skill</th></tr></thead><tr><td>Premier</td><td>5000</td></tr>";
        let parsed = rows(body);
        assert_eq!(parsed[0], vec!["Matchmaking Mode", "Skill"]);
        assert_eq!(parsed[1], vec!["Premier", "5000"]);
    }

    #[test]
    fn stamps_convert_to_unix() {
        assert_eq!(
            stamp("2031-04-05 06:07:08"),
            Some(epoch(2031, 4, 5, 6, 7, 8))
        );
        assert_eq!(stamp("1970-01-01 00:00:00"), Some(0));
        assert_eq!(stamp("2000-02-29 12:00:00"), Some(951825600));
        assert_eq!(stamp("no date here"), None);
        assert_eq!(stamp("2031-13-05 06:07:08"), None);
    }

    #[test]
    fn numbers_tolerate_separators() {
        assert_eq!(number("18,450"), Some(18450));
        assert_eq!(number(" 1 234 "), Some(1234));
        assert_eq!(number("-3"), Some(-3));
        assert_eq!(number("abc"), None);
    }

    #[test]
    fn xml_fields_unwrap_cdata() {
        let body = "<profile><steamID><![CDATA[Some One]]></steamID><avatarFull><![CDATA[https://x/y.jpg]]></avatarFull><privacyState>public</privacyState><onlineState>in-game</onlineState></profile>";
        assert_eq!(field(body, "steamID").as_deref(), Some("Some One"));
        assert_eq!(
            field(body, "avatarFull").as_deref(),
            Some("https://x/y.jpg")
        );
        assert_eq!(field(body, "privacyState").as_deref(), Some("public"));
        assert_eq!(field(body, "missing"), None);
    }
}
