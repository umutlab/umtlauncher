//! Offline accounts and the Microsoft sign-in. Tokens are stored encrypted with Windows DPAPI.
use crate::config::Account;
use crate::net::AGENT;
use anyhow::{Context, Result, bail};
use base64::{Engine, prelude::BASE64_STANDARD};
use md5::{Digest, Md5};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::io::{ErrorKind, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Application id and redirect ports registered by Legacy Launcher, as in the Java version.
const CLIENT_ID: &str = "a332a5f6-c4dc-45b6-9fe3-d881490252b2";
const SCOPE: &str = "Xboxlive.signin offline_access";
const PORTS: [u16; 4] = [46521, 47522, 48523, 49524];
const TOKEN_URL: &str = "https://login.live.com/oauth20_token.srf";

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Tokens {
    refresh: String,
    access: String,
    expires: u64,
}

pub fn offline(name: &str) -> Result<Account> {
    let valid = (3..=16).contains(&name.len()) && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
    if !valid {
        bail!("Ad 3-16 karakter olmalı; yalnızca İngilizce harf, rakam ve _ kullanılabilir.");
    }
    // Same id as Java's UUID.nameUUIDFromBytes, so existing worlds keep the inventory.
    let mut id: [u8; 16] = Md5::digest(format!("OfflinePlayer:{name}")).into();
    id[6] = id[6] & 0x0f | 0x30;
    id[8] = id[8] & 0x3f | 0x80;
    Ok(Account { name: name.into(), uuid: id.iter().map(|b| format!("{b:02x}")).collect(), microsoft: None })
}

/// Returns the game access token, renewing the session when it is about to expire.
pub fn access_token(account: &mut Account) -> Result<String> {
    const OFFLINE: &str = "0";
    let Some(tokens) = &account.microsoft else { return Ok(OFFLINE.into()) };
    if tokens.expires <= now() + 300 {
        let refresh = unprotect(&tokens.refresh)?;
        match sign_in(&[("grant_type", "refresh_token"), ("refresh_token", &refresh)]) {
            Ok(renewed) => *account = renewed,
            // Without a connection the account still works in single player.
            Err(error) if is_unreachable(&error) => return Ok(OFFLINE.into()),
            Err(error) => return Err(error.context("Microsoft oturumu yenilenemedi. Hesabı yeniden ekle.")),
        }
    }
    unprotect(&account.microsoft.as_ref().context("Oturum bilgisi yok")?.access)
}

fn is_unreachable(error: &anyhow::Error) -> bool {
    match error.downcast_ref::<ureq::Error>() {
        Some(ureq::Error::StatusCode(code)) => *code >= 500,
        other => other.is_some(),
    }
}

/// Listens on both addresses of `localhost`, so that no other program can receive the redirect.
fn listen(port: u16) -> Option<Vec<TcpListener>> {
    let mut listeners = vec![TcpListener::bind(("127.0.0.1", port)).ok()?];
    match TcpListener::bind(("::1", port)) {
        Ok(listener) => listeners.push(listener),
        Err(e) if matches!(e.kind(), ErrorKind::AddrInUse | ErrorKind::PermissionDenied) => return None,
        Err(_) => {} // IPv6 is switched off.
    }
    listeners.iter().all(|l| l.set_nonblocking(true).is_ok()).then_some(listeners)
}

pub fn microsoft_login(cancel: &AtomicBool) -> Result<Account> {
    let (port, listeners) =
        PORTS.iter().find_map(|port| Some((port, listen(*port)?))).context("Oturum açma için yerel port açılamadı.")?;
    let redirect = format!("http://localhost:{port}");
    let mut random = [0u8; 24];
    getrandom::fill(&mut random)?;
    let state: String = random.iter().map(|b| format!("{b:02x}")).collect();
    let url = format!(
        "https://login.live.com/oauth20_authorize.srf?client_id={CLIENT_ID}&response_type=code\
         &redirect_uri={}&scope={}&state={state}&prompt=select_account",
        redirect.replace(':', "%3A").replace('/', "%2F"),
        SCOPE.replace(' ', "%20"),
    );
    crate::open(&url)?;
    let code = wait_for_code(&listeners, &state, cancel)?;
    sign_in(&[("grant_type", "authorization_code"), ("code", &code), ("redirect_uri", &redirect)])
}

fn wait_for_code(listeners: &[TcpListener], state: &str, cancel: &AtomicBool) -> Result<String> {
    let deadline = Instant::now() + Duration::from_secs(300);
    while Instant::now() < deadline {
        if cancel.load(Relaxed) {
            bail!("Oturum açma iptal edildi.");
        }
        for listener in listeners {
            // A stray or broken local connection must not end the sign-in.
            if let Ok((stream, _)) = listener.accept()
                && let Ok(Some(answer)) = answer_browser(stream, state)
            {
                return answer.context("Microsoft oturum açmayı tamamlamadı.");
            }
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    bail!("Oturum açma süresi doldu.")
}

/// `None` means the request was not our redirect; `Some(None)` means the user declined.
fn answer_browser(mut stream: TcpStream, state: &str) -> Result<Option<Option<String>>> {
    let deadline = Instant::now() + Duration::from_secs(3);
    stream.set_nonblocking(false)?;
    stream.set_write_timeout(Some(Duration::from_secs(2)))?;
    let mut request = Vec::new();
    let mut buffer = [0; 4096];
    while request.len() < 16 << 10 && !request.windows(2).any(|w| w == b"\r\n") {
        let left = deadline.checked_duration_since(Instant::now()).filter(|d| !d.is_zero());
        stream.set_read_timeout(Some(left.context("Bağlantı çok yavaş")?))?;
        match stream.read(&mut buffer)? {
            0 => break,
            n => request.extend_from_slice(&buffer[..n]),
        }
    }
    let answer = parse_redirect(&String::from_utf8_lossy(&request), state);
    let (status, text) = match &answer {
        Some(Some(_)) => ("200 OK", "Oturum açıldı. Bu sekmeyi kapatıp UMTLAUNCHER'a dönebilirsin."),
        Some(None) => ("200 OK", "Oturum açma tamamlanmadı. UMTLAUNCHER'dan yeniden deneyebilirsin."),
        None => ("404 Not Found", ""),
    };
    let body = format!("<!doctype html><html lang=tr><meta charset=utf-8><title>UMTLAUNCHER</title><p>{text}");
    // The answer is already known, so a browser that hangs up early changes nothing.
    let _ = write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    Ok(answer)
}

fn parse_redirect(request: &str, state: &str) -> Option<Option<String>> {
    let query = request.strip_prefix("GET /?")?.split_whitespace().next()?;
    let value = |key: &str| query.split('&').find_map(|pair| pair.strip_prefix(key)?.strip_prefix('='));
    (value("state")? == state).then(|| value("code").map(percent_decode))
}

fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let digits = bytes.get(i + 1..i + 3).filter(|_| bytes[i] == b'%');
        let decoded = digits.and_then(|d| std::str::from_utf8(d).ok()).and_then(|d| u8::from_str_radix(d, 16).ok());
        i += if decoded.is_some() { 3 } else { 1 };
        out.push(decoded.unwrap_or(bytes[i - 1]));
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn sign_in(grant: &[(&str, &str)]) -> Result<Account> {
    let mut form = vec![("client_id", CLIENT_ID), ("scope", SCOPE)];
    form.extend_from_slice(grant);
    let microsoft: Value = AGENT.post(TOKEN_URL).send_form(form)?.body_mut().read_json()?;

    let xbox = xbox_token(
        "https://user.auth.xboxlive.com/user/authenticate",
        json!({
            "Properties": {
                "AuthMethod": "RPS", "SiteName": "user.auth.xboxlive.com",
                "RpsTicket": format!("d={}", text(&microsoft, "access_token")?),
            },
            "RelyingParty": "http://auth.xboxlive.com", "TokenType": "JWT",
        }),
    )?;
    let xsts = xbox_token(
        "https://xsts.auth.xboxlive.com/xsts/authorize",
        json!({
            "Properties": { "SandboxId": "RETAIL", "UserTokens": [text(&xbox, "Token")?] },
            "RelyingParty": "rp://api.minecraftservices.com/", "TokenType": "JWT",
        }),
    )?;
    let hash = xsts["DisplayClaims"]["xui"][0]["uhs"].as_str().context("Xbox yanıtı eksik")?;
    let game: Value = AGENT
        .post("https://api.minecraftservices.com/authentication/login_with_xbox")
        .send_json(json!({ "identityToken": format!("XBL3.0 x={hash};{}", text(&xsts, "Token")?) }))?
        .body_mut()
        .read_json()?;
    let access = text(&game, "access_token")?;

    let profile = AGENT
        .get("https://api.minecraftservices.com/minecraft/profile")
        .header("Authorization", format!("Bearer {access}"))
        .call();
    let profile: Value = match profile {
        Ok(mut response) => response.body_mut().read_json()?,
        Err(ureq::Error::StatusCode(404)) => {
            bail!("Bu Microsoft hesabında Minecraft: Java Edition profili yok.")
        }
        Err(error) => return Err(error.into()),
    };
    Ok(Account {
        name: text(&profile, "name")?.into(),
        uuid: text(&profile, "id")?.into(),
        microsoft: Some(Tokens {
            refresh: protect(text(&microsoft, "refresh_token")?)?,
            access: protect(access)?,
            expires: now() + game["expires_in"].as_u64().unwrap_or(0),
        }),
    })
}

fn xbox_token(url: &str, body: Value) -> Result<Value> {
    let mut response = AGENT
        .post(url)
        .config()
        .http_status_as_error(false)
        .build()
        .header("Accept", "application/json")
        .send_json(body)?;
    if response.status().is_success() {
        return Ok(response.body_mut().read_json()?);
    }
    let error: Value = response.body_mut().read_json().unwrap_or_default();
    match error["XErr"].as_u64() {
        Some(2148916233) => bail!("Bu Microsoft hesabının Xbox profili yok. Önce xbox.com üzerinden oluştur."),
        Some(2148916235) => bail!("Xbox Live bu hesabın ülkesinde kullanılamıyor."),
        Some(2148916236..=2148916238) => bail!("Çocuk hesabı için bir yetişkinin Xbox aile izni gerekiyor."),
        _ => bail!("Xbox oturumu açılamadı (HTTP {}).", response.status().as_u16()),
    }
}

fn text<'a>(json: &'a Value, key: &str) -> Result<&'a str> {
    json[key].as_str().with_context(|| format!("Sunucu yanıtında {key} yok"))
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

fn protect(secret: &str) -> Result<String> {
    Ok(BASE64_STANDARD.encode(dpapi(secret.as_bytes(), true)?))
}

fn unprotect(stored: &str) -> Result<String> {
    let bytes = dpapi(&BASE64_STANDARD.decode(stored)?, false)
        .context("Kayıtlı oturum bu Windows hesabında açılamadı. Hesabı yeniden ekle.")?;
    Ok(String::from_utf8(bytes)?)
}

fn dpapi(input: &[u8], encrypt: bool) -> Result<Vec<u8>> {
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{
        CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
    };
    let source = CRYPT_INTEGER_BLOB { cbData: input.len().try_into()?, pbData: input.as_ptr().cast_mut() };
    let mut result = CRYPT_INTEGER_BLOB { cbData: 0, pbData: null_mut() };
    // SAFETY: `source` points to `input`, which outlives the call and is only read. On success
    // Windows sets `result` to a buffer of `cbData` bytes that is copied once and then freed.
    unsafe {
        let ok = if encrypt {
            CryptProtectData(&source, null(), null(), null(), null(), CRYPTPROTECT_UI_FORBIDDEN, &mut result)
        } else {
            CryptUnprotectData(&source, null_mut(), null(), null(), null(), CRYPTPROTECT_UI_FORBIDDEN, &mut result)
        };
        if ok == 0 {
            return Err(std::io::Error::last_os_error().into());
        }
        let bytes = std::slice::from_raw_parts(result.pbData, result.cbData as usize).to_vec();
        LocalFree(result.pbData.cast());
        Ok(bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offline_id_matches_java() {
        // UUID.nameUUIDFromBytes("OfflinePlayer:Notch")
        assert_eq!(offline("Notch").unwrap().uuid, "b50ad385829d3141a2167e7d7539ba7f");
        for bad in ["ab", "with space", "ümit", "--demo;", "seventeen_letters"] {
            assert!(offline(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn redirect_requires_matching_state() {
        let ok = "GET /?code=M.C5%2Ba%21&state=abc HTTP/1.1\r\n";
        assert_eq!(parse_redirect(ok, "abc"), Some(Some("M.C5+a!".into())));
        assert_eq!(parse_redirect(ok, "other"), None);
        assert_eq!(parse_redirect("GET /favicon.ico HTTP/1.1", "abc"), None);
        assert_eq!(parse_redirect("GET /?error=access_denied&state=abc HTTP/1.1", "abc"), Some(None));
        assert_eq!(percent_decode("a%2"), "a%2");
    }

    #[test]
    fn redirect_arrives_on_either_localhost_address() {
        let listeners = listen(0).unwrap();
        for listener in &listeners {
            let mut browser = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
            browser.write_all(b"GET /?code=ok&state=s HTTP/1.1\r\n\r\n").unwrap();
            assert_eq!(wait_for_code(&listeners, "s", &AtomicBool::new(false)).unwrap(), "ok");
        }
        // Another program that already holds one of the addresses makes the port unusable.
        let taken = TcpListener::bind("[::1]:0").unwrap();
        assert!(listen(taken.local_addr().unwrap().port()).is_none());
    }

    #[test]
    fn only_a_missing_connection_counts_as_offline() {
        assert!(is_unreachable(&ureq::Error::HostNotFound.into()));
        assert!(!is_unreachable(&ureq::Error::StatusCode(400).into()));
        assert!(!is_unreachable(&anyhow::anyhow!("Xbox")));
    }

    #[test]
    fn tokens_are_encrypted_at_rest() {
        let stored = protect("secret-token").unwrap();
        assert!(!stored.contains("secret"));
        assert_eq!(unprotect(&stored).unwrap(), "secret-token");
    }
}
