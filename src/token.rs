use base64::Engine;
use serde::Deserialize;

use crate::fault::{Fault, Outcome};

pub struct Claims {
    pub sid: u64,
    pub expires: u64,
    steam_issued: bool,
    client_bound: bool,
}

impl Claims {
    pub fn steam_client(&self) -> bool {
        self.steam_issued && self.client_bound
    }
}

#[derive(Deserialize)]
struct Payload {
    sub: Option<String>,
    exp: Option<u64>,
    iss: Option<String>,
    aud: Option<Audience>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Audience {
    Single(String),
    List(Vec<String>),
}

impl Audience {
    fn covers_client(&self) -> bool {
        match self {
            Audience::Single(one) => one.split_whitespace().any(|part| part == "client"),
            Audience::List(many) => many.iter().any(|part| part == "client"),
        }
    }
}

pub fn parse(token: &str) -> Outcome<Claims> {
    let token = token.trim();
    let mut segments = token.split('.');
    let (_header, payload, _signature) = match (segments.next(), segments.next(), segments.next()) {
        (Some(h), Some(p), Some(s))
            if !h.is_empty() && !p.is_empty() && !s.is_empty() && segments.next().is_none() =>
        {
            (h, p, s)
        }
        _ => return Err(Fault::Token("That doesn't look like a Steam login token.")),
    };
    let bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(payload)
        .map_err(|_| Fault::Token("The login token couldn't be read."))?;
    let payload: Payload = serde_json::from_slice(&bytes)
        .map_err(|_| Fault::Token("The login token couldn't be read."))?;
    let sid = payload
        .sub
        .as_deref()
        .and_then(|raw| raw.parse::<u64>().ok())
        .filter(|value| *value >= 7_656_119_796_026_572_8)
        .ok_or(Fault::Token("The token is missing its SteamID."))?;
    Ok(Claims {
        sid,
        expires: payload.exp.unwrap_or(0),
        steam_issued: payload.iss.as_deref() == Some("steam"),
        client_bound: payload.aud.map(|a| a.covers_client()).unwrap_or(false),
    })
}

pub fn split_line(line: &str) -> Outcome<(String, String)> {
    let line = line.trim();
    let (login, token) = line.split_once("----").ok_or(Fault::Line)?;
    let login = login.trim();
    let token = token.trim().split('|').next().unwrap_or("").trim();
    if login.is_empty() || token.is_empty() {
        return Err(Fault::Line);
    }
    if login.len() > 64 || login.chars().any(|c| c.is_control()) {
        return Err(Fault::Token("That account name can't be used."));
    }
    Ok((login.to_string(), token.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn token_with(payload: &str) -> String {
        let encoded = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(payload);
        format!("eyJhbGciOiJFZERTQSJ9.{encoded}.c2ln")
    }

    #[test]
    fn reads_a_client_refresh_token() {
        let token = token_with(
            r#"{"iss":"steam","sub":"76561198000000001","aud":["client","web"],"exp":4102444800}"#,
        );
        let claims = parse(&token).unwrap();
        assert_eq!(claims.sid, 76561198000000001);
        assert_eq!(claims.expires, 4102444800);
        assert!(claims.steam_client());
        assert!(claims.expires > crate::vault::now());
    }

    #[test]
    fn accepts_a_single_audience_string() {
        let token = token_with(
            r#"{"iss":"steam","sub":"76561198000000001","aud":"client renew","exp":4102444800}"#,
        );
        assert!(parse(&token).unwrap().steam_client());
    }

    #[test]
    fn rejects_foreign_or_malformed_tokens() {
        assert!(parse("not-a-token").is_err());
        assert!(parse("a.b.c.d").is_err());
        assert!(parse("eyJhbGciOiJFZERTQSJ9.!!!.c2ln").is_err());
        let web = token_with(
            r#"{"iss":"steam","sub":"76561198000000001","aud":["web"],"exp":4102444800}"#,
        );
        assert!(!parse(&web).unwrap().steam_client());
        let other = token_with(
            r#"{"iss":"example","sub":"76561198000000001","aud":["client"],"exp":4102444800}"#,
        );
        assert!(!parse(&other).unwrap().steam_client());
        let no_sub = token_with(r#"{"iss":"steam","aud":["client"],"exp":4102444800}"#);
        assert!(parse(&no_sub).is_err());
        let tiny_sid =
            token_with(r#"{"iss":"steam","sub":"123","aud":["client"],"exp":4102444800}"#);
        assert!(parse(&tiny_sid).is_err());
    }

    #[test]
    fn expired_tokens_are_flagged() {
        let token =
            token_with(r#"{"iss":"steam","sub":"76561198000000001","aud":["client"],"exp":1}"#);
        assert!(parse(&token).unwrap().expires <= crate::vault::now());
    }

    #[test]
    fn splits_credentials() {
        let (login, token) = split_line("  some_user----eyJabc.def.ghi|meta  ").unwrap();
        assert_eq!(login, "some_user");
        assert_eq!(token, "eyJabc.def.ghi");
        assert!(split_line("only-token").is_err());
        assert!(split_line("----token").is_err());
        assert!(split_line("user----").is_err());
    }
}
