use std::fs;
use std::path::Path;
use std::sync::Mutex;

use crate::fault::{Fault, Outcome};
use crate::vault::Entry;
use crate::vdf::{self, Node};

const ID_BASE: u64 = 7_656_119_796_026_572_8;
const PERSONA_INVISIBLE: u8 = 7;
const CLIENT_PROCESSES: [&str; 5] = [
    "steam.exe",
    "steamwebhelper.exe",
    "steamservice.exe",
    "steamerrorreporter.exe",
    "streaming_client.exe",
];

static SESSION: Mutex<()> = Mutex::new(());

pub fn cache_key(login: &str) -> String {
    let digest = crc32fast::hash(login.to_lowercase().as_bytes());
    let hex = format!("{digest:08x}");
    let trimmed = hex.trim_start_matches('0');
    format!("{}1", if trimmed.is_empty() { "0" } else { trimmed })
}

pub fn userdata_id(sid: u64) -> Option<u32> {
    sid.checked_sub(ID_BASE)
        .and_then(|offset| u32::try_from(offset).ok())
}

pub fn merge_config(root: &mut Node, login: &str, sid: u64) {
    let steam = root
        .branch("InstallConfigStore")
        .branch("Software")
        .branch("Valve")
        .branch("Steam");
    steam
        .branch("Accounts")
        .branch(login)
        .set("SteamID", &sid.to_string());
    if steam.get("AlwaysShowUserChooser").is_some() {
        steam.set("AlwaysShowUserChooser", "0");
    }
}

pub fn merge_users(root: &mut Node, login: &str, sid: u64, stamp: u64) {
    let users = root.branch("users");
    let sid_text = sid.to_string();
    for (key, node) in users.pairs().to_vec() {
        if key != sid_text {
            if let Node::Branch(_) = node {
                users.branch(&key).set("MostRecent", "0");
            }
        }
    }
    let record = users.branch(&sid_text);
    record.set("AccountName", login);
    if record
        .get("PersonaName")
        .and_then(Node::text)
        .unwrap_or("")
        .is_empty()
    {
        record.set("PersonaName", login);
    }
    record.set("RememberPassword", "1");
    record.set("WantsOfflineMode", "0");
    record.set("SkipOfflineModeWarning", "0");
    record.set("AllowAutoLogin", "1");
    record.set("MostRecent", "1");
    record.set("Timestamp", &stamp.to_string());
}

pub fn merge_cache(root: &mut Node, key: &str, blob: &str) {
    root.branch("MachineUserConfigStore")
        .branch("Software")
        .branch("Valve")
        .branch("Steam")
        .branch("ConnectCache")
        .set(key, blob);
}

pub fn merge_localconfig(root: &mut Node, sid: u64) {
    let Some(folder) = userdata_id(sid) else {
        return;
    };
    let store = root.branch("UserLocalConfigStore");
    let friends = store.branch("friends");
    friends.set("SignIntoFriends", "1");
    friends.set("PersonaStateDesired", &PERSONA_INVISIBLE.to_string());
    store.branch("WebStorage").set(
        &format!("FriendStoreLocalPrefs_{folder}"),
        &format!("{{\"ePersonaState\":{PERSONA_INVISIBLE},\"strNonFriendsAllowedToMsg\":\"\"}}"),
    );
}

pub fn demote_everyone(root: &mut Node) {
    if let Some(users) = root.get("users") {
        for (key, node) in users.pairs().to_vec() {
            if let Node::Branch(_) = node {
                root.branch("users").branch(&key).set("MostRecent", "0");
            }
        }
    }
}

fn io_fault(action: &str, error: &std::io::Error) -> Fault {
    if error.kind() == std::io::ErrorKind::PermissionDenied {
        Fault::Denied
    } else {
        Fault::Io(action.to_string())
    }
}

fn patch_file(path: &Path, edit: impl FnOnce(&mut Node)) -> Outcome<()> {
    let label = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let mut tree = if path.exists() {
        let text = fs::read_to_string(path).map_err(|e| io_fault(&format!("read {label}"), &e))?;
        vdf::parse(&text).map_err(|_| Fault::Io(format!("read {label}")))?
    } else {
        Node::empty()
    };
    edit(&mut tree);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| io_fault("create the Steam folder", &e))?;
    }
    fs::write(path, vdf::render(&tree)).map_err(|e| io_fault(&format!("write {label}"), &e))
}

#[cfg(windows)]
mod platform {
    use super::*;
    use std::os::windows::process::CommandExt;
    use std::path::PathBuf;
    use std::process::Command;
    use windows_sys::core::{w, BOOL};
    use windows_sys::Win32::Foundation::{CloseHandle, LocalFree, HANDLE, HLOCAL, HWND};
    use windows_sys::Win32::Security::Cryptography::{CryptProtectData, CRYPT_INTEGER_BLOB};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER,
        KEY_READ, KEY_SET_VALUE, REG_DWORD, REG_SZ,
    };
    use windows_sys::Win32::UI::Shell::{IsUserAnAdmin, ShellExecuteW};
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    const NO_WINDOW: u32 = 0x0800_0000;

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn open_steam_key(access: u32) -> Option<HKEY> {
        let mut key: HKEY = std::ptr::null_mut();
        let status = unsafe {
            RegOpenKeyExW(
                HKEY_CURRENT_USER,
                w!("Software\\Valve\\Steam"),
                0,
                access,
                &mut key,
            )
        };
        if status == 0 {
            Some(key)
        } else {
            None
        }
    }

    pub fn install_dir() -> Outcome<PathBuf> {
        let key = open_steam_key(KEY_READ).ok_or(Fault::NoSteam)?;
        let mut buffer = [0u16; 1024];
        let mut size = (buffer.len() * 2) as u32;
        let status = unsafe {
            RegQueryValueExW(
                key,
                w!("SteamPath"),
                std::ptr::null(),
                std::ptr::null_mut(),
                buffer.as_mut_ptr() as *mut u8,
                &mut size,
            )
        };
        unsafe { RegCloseKey(key) };
        if status != 0 {
            return Err(Fault::NoSteam);
        }
        let end = buffer.iter().position(|c| *c == 0).unwrap_or(buffer.len());
        let text = String::from_utf16_lossy(&buffer[..end]).replace('/', "\\");
        if text.is_empty() {
            return Err(Fault::NoSteam);
        }
        Ok(PathBuf::from(text))
    }

    pub fn elevated() -> bool {
        unsafe { IsUserAnAdmin() != 0 }
    }

    pub fn relaunch_elevated() -> bool {
        let Ok(exe) = std::env::current_exe() else {
            return false;
        };
        let path = wide(&exe.to_string_lossy());
        let result = unsafe {
            ShellExecuteW(
                std::ptr::null_mut() as HWND,
                w!("runas"),
                path.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                SW_SHOWNORMAL,
            )
        };
        result as isize > 32
    }

    pub fn active_login() -> Option<String> {
        let key = open_steam_key(KEY_READ)?;
        let mut buffer = [0u16; 256];
        let mut size = (buffer.len() * 2) as u32;
        let status = unsafe {
            RegQueryValueExW(
                key,
                w!("AutoLoginUser"),
                std::ptr::null(),
                std::ptr::null_mut(),
                buffer.as_mut_ptr() as *mut u8,
                &mut size,
            )
        };
        unsafe { RegCloseKey(key) };
        if status != 0 {
            return None;
        }
        let end = buffer.iter().position(|c| *c == 0).unwrap_or(buffer.len());
        let text = String::from_utf16_lossy(&buffer[..end]);
        if text.is_empty() {
            None
        } else {
            Some(text)
        }
    }

    fn remember(login: &str) -> Outcome<()> {
        let key = open_steam_key(KEY_SET_VALUE).ok_or(Fault::Denied)?;
        let name = wide(login);
        let bytes =
            unsafe { std::slice::from_raw_parts(name.as_ptr() as *const u8, name.len() * 2) };
        let status = unsafe {
            RegSetValueExW(
                key,
                w!("AutoLoginUser"),
                0,
                REG_SZ,
                bytes.as_ptr(),
                bytes.len() as u32,
            )
        };
        let one: u32 = 1;
        let status2 = unsafe {
            RegSetValueExW(
                key,
                w!("RememberPassword"),
                0,
                REG_DWORD,
                &one as *const u32 as *const u8,
                4,
            )
        };
        unsafe { RegCloseKey(key) };
        if status != 0 || status2 != 0 {
            return Err(Fault::Denied);
        }
        Ok(())
    }

    fn client_running() -> bool {
        let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
        if snapshot == (-1isize as HANDLE) {
            return false;
        }
        let mut entry = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..unsafe { std::mem::zeroed() }
        };
        let mut found = false;
        let mut more = unsafe { Process32FirstW(snapshot, &mut entry) };
        while more != 0 {
            let end = entry
                .szExeFile
                .iter()
                .position(|c| *c == 0)
                .unwrap_or(entry.szExeFile.len());
            let name = String::from_utf16_lossy(&entry.szExeFile[..end]);
            if name.eq_ignore_ascii_case("steam.exe") {
                found = true;
                break;
            }
            more = unsafe { Process32NextW(snapshot, &mut entry) };
        }
        unsafe { CloseHandle(snapshot) };
        found
    }

    pub fn stop_client() {
        for image in CLIENT_PROCESSES {
            let _ = Command::new("taskkill")
                .args(["/F", "/T", "/IM", image])
                .creation_flags(NO_WINDOW)
                .output();
        }
        for _ in 0..30 {
            if !client_running() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(200));
        }
        std::thread::sleep(std::time::Duration::from_millis(400));
    }

    pub fn protect(token: &str, login: &str) -> Outcome<String> {
        let data = token.as_bytes();
        let entropy = login.as_bytes();
        let input = CRYPT_INTEGER_BLOB {
            cbData: data.len() as u32,
            pbData: data.as_ptr() as *mut u8,
        };
        let salt = CRYPT_INTEGER_BLOB {
            cbData: entropy.len() as u32,
            pbData: entropy.as_ptr() as *mut u8,
        };
        let description = wide("BObfuscateBuffer");
        let mut output = CRYPT_INTEGER_BLOB {
            cbData: 0,
            pbData: std::ptr::null_mut(),
        };
        let ok: BOOL = unsafe {
            CryptProtectData(
                &input,
                description.as_ptr(),
                &salt,
                std::ptr::null(),
                std::ptr::null(),
                0x11,
                &mut output,
            )
        };
        if ok == 0 {
            return Err(Fault::Io("encrypt the login token".into()));
        }
        let bytes = unsafe { std::slice::from_raw_parts(output.pbData, output.cbData as usize) };
        let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
        unsafe { LocalFree(output.pbData as HLOCAL) };
        Ok(hex)
    }

    pub fn start_client(dir: &Path) {
        let exe = dir.join("steam.exe");
        if exe.exists() {
            let _ = Command::new(exe).creation_flags(NO_WINDOW).spawn();
        } else {
            unsafe {
                ShellExecuteW(
                    std::ptr::null_mut() as HWND,
                    w!("open"),
                    w!("steam://open/main"),
                    std::ptr::null(),
                    std::ptr::null(),
                    SW_SHOWNORMAL,
                )
            };
        }
    }

    pub fn sign_in(entry: &Entry) -> Outcome<String> {
        let _guard = SESSION.try_lock().map_err(|_| Fault::Busy)?;
        let dir = install_dir()?;
        let login = entry.login.to_lowercase();
        let folder =
            userdata_id(entry.sid).ok_or(Fault::Token("The token is missing its SteamID."))?;
        stop_client();

        let config = dir.join("config");
        patch_file(&config.join("config.vdf"), |tree| {
            merge_config(tree, &login, entry.sid)
        })?;
        patch_file(&config.join("loginusers.vdf"), |tree| {
            merge_users(tree, &login, entry.sid, crate::vault::now())
        })?;

        let local = std::env::var("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_default()
            .join("Steam");
        let blob = protect(&entry.token, &login)?;
        patch_file(&local.join("local.vdf"), |tree| {
            merge_cache(tree, &cache_key(&login), &blob)
        })?;

        let personal = dir
            .join("userdata")
            .join(folder.to_string())
            .join("config")
            .join("localconfig.vdf");
        patch_file(&personal, |tree| merge_localconfig(tree, entry.sid))?;

        remember(&login)?;
        start_client(&dir);
        Ok(format!("Signed in as {}. Steam is starting.", entry.login))
    }

    pub fn sign_out() -> Outcome<String> {
        let _guard = SESSION.try_lock().map_err(|_| Fault::Busy)?;
        let dir = install_dir()?;
        stop_client();
        remember("")?;
        let loginusers = dir.join("config").join("loginusers.vdf");
        if loginusers.exists() {
            let _ = patch_file(&loginusers, demote_everyone);
        }
        Ok("Signed out. Steam will ask which account to use.".into())
    }

    pub fn wipe() -> Outcome<String> {
        let _guard = SESSION.try_lock().map_err(|_| Fault::Busy)?;
        let dir = install_dir()?;
        stop_client();
        for name in ["config.vdf", "loginusers.vdf"] {
            let path = dir.join("config").join(name);
            if path.exists() {
                fs::remove_file(&path).map_err(|e| io_fault(&format!("delete {name}"), &e))?;
            }
        }
        let local = std::env::var("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_default()
            .join("Steam");
        if local.exists() {
            fs::remove_dir_all(&local).map_err(|e| io_fault("delete the Steam cache", &e))?;
        }
        Ok("Steam data cleared on this PC.".into())
    }
}

#[cfg(windows)]
pub use platform::{active_login, elevated, relaunch_elevated, sign_in, sign_out, wipe};

#[cfg(not(windows))]
pub fn active_login() -> Option<String> {
    None
}

#[cfg(not(windows))]
pub fn elevated() -> bool {
    true
}

#[cfg(not(windows))]
pub fn relaunch_elevated() -> bool {
    false
}

#[cfg(not(windows))]
pub fn sign_in(_entry: &Entry) -> Outcome<String> {
    Err(Fault::Platform)
}

#[cfg(not(windows))]
pub fn sign_out() -> Outcome<String> {
    Err(Fault::Platform)
}

#[cfg(not(windows))]
pub fn wipe() -> Outcome<String> {
    Err(Fault::Platform)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cache_keys_follow_steam() {
        assert_eq!(cache_key("Some_User"), cache_key("some_user"));
        let key = cache_key("some_user");
        assert!(key.ends_with('1'));
        assert!(key.chars().all(|c| c.is_ascii_hexdigit()));
        assert_eq!(cache_key(""), "01");
    }

    #[test]
    fn userdata_folders_match_the_id_offset() {
        assert_eq!(userdata_id(76561197960265728), Some(0));
        assert_eq!(userdata_id(76561198000000001), Some(39734273));
        assert_eq!(userdata_id(123), None);
    }

    #[test]
    fn config_merge_keeps_other_accounts() {
        let mut tree = vdf::parse("\"InstallConfigStore\"\n{\n\t\"Software\"\n\t{\n\t\t\"Valve\"\n\t\t{\n\t\t\t\"Steam\"\n\t\t\t{\n\t\t\t\t\"Accounts\"\n\t\t\t\t{\n\t\t\t\t\t\"existing\"\n\t\t\t\t\t{\n\t\t\t\t\t\t\"SteamID\"\t\t\"76561198000000002\"\n\t\t\t\t\t}\n\t\t\t\t}\n\t\t\t\t\"AlwaysShowUserChooser\"\t\t\"1\"\n\t\t\t}\n\t\t}\n\t}\n}\n").unwrap();
        merge_config(&mut tree, "new_user", 76561198000000001);
        let steam = tree
            .get("InstallConfigStore")
            .unwrap()
            .get("Software")
            .unwrap()
            .get("Valve")
            .unwrap()
            .get("Steam")
            .unwrap();
        let accounts = steam.get("Accounts").unwrap();
        assert_eq!(accounts.pairs().len(), 2);
        assert_eq!(
            accounts
                .get("new_user")
                .unwrap()
                .get("SteamID")
                .unwrap()
                .text(),
            Some("76561198000000001")
        );
        assert_eq!(
            steam.get("AlwaysShowUserChooser").unwrap().text(),
            Some("0")
        );
    }

    #[test]
    fn users_merge_marks_one_recent() {
        let mut tree = vdf::parse("\"users\"\n{\n\t\"76561198000000002\"\n\t{\n\t\t\"AccountName\"\t\t\"other\"\n\t\t\"PersonaName\"\t\t\"Other Persona\"\n\t\t\"MostRecent\"\t\t\"1\"\n\t}\n}\n").unwrap();
        merge_users(&mut tree, "new_user", 76561198000000001, 1700000000);
        let users = tree.get("users").unwrap();
        let other = users.get("76561198000000002").unwrap();
        assert_eq!(other.get("MostRecent").unwrap().text(), Some("0"));
        assert_eq!(
            other.get("PersonaName").unwrap().text(),
            Some("Other Persona")
        );
        let fresh = users.get("76561198000000001").unwrap();
        assert_eq!(fresh.get("AccountName").unwrap().text(), Some("new_user"));
        assert_eq!(fresh.get("MostRecent").unwrap().text(), Some("1"));
        assert_eq!(fresh.get("AllowAutoLogin").unwrap().text(), Some("1"));
        assert_eq!(fresh.get("Timestamp").unwrap().text(), Some("1700000000"));
        merge_users(&mut tree, "new_user", 76561198000000001, 1700000001);
        assert_eq!(tree.get("users").unwrap().pairs().len(), 2);
    }

    #[test]
    fn cache_merge_keeps_other_blobs() {
        let mut tree = vdf::parse("\"MachineUserConfigStore\"\n{\n\t\"Software\"\n\t{\n\t\t\"Valve\"\n\t\t{\n\t\t\t\"Steam\"\n\t\t\t{\n\t\t\t\t\"ConnectCache\"\n\t\t\t\t{\n\t\t\t\t\t\"aa11\"\t\t\"oldblob\"\n\t\t\t\t}\n\t\t\t}\n\t\t}\n\t}\n}\n").unwrap();
        merge_cache(&mut tree, "bb21", "newblob");
        let cache = tree
            .get("MachineUserConfigStore")
            .unwrap()
            .get("Software")
            .unwrap()
            .get("Valve")
            .unwrap()
            .get("Steam")
            .unwrap()
            .get("ConnectCache")
            .unwrap();
        assert_eq!(cache.get("aa11").unwrap().text(), Some("oldblob"));
        assert_eq!(cache.get("bb21").unwrap().text(), Some("newblob"));
        merge_cache(&mut tree, "bb21", "replaced");
        let cache = tree
            .get("MachineUserConfigStore")
            .unwrap()
            .get("Software")
            .unwrap()
            .get("Valve")
            .unwrap()
            .get("Steam")
            .unwrap()
            .get("ConnectCache")
            .unwrap();
        assert_eq!(cache.pairs().len(), 2);
        assert_eq!(cache.get("bb21").unwrap().text(), Some("replaced"));
    }

    #[test]
    fn localconfig_merge_preserves_settings() {
        let mut tree = vdf::parse("\"UserLocalConfigStore\"\n{\n\t\"friends\"\n\t{\n\t\t\"SignIntoFriends\"\t\t\"0\"\n\t}\n\t\"system\"\n\t{\n\t\t\"EnableGameOverlay\"\t\t\"1\"\n\t}\n}\n").unwrap();
        merge_localconfig(&mut tree, 76561198000000001);
        let store = tree.get("UserLocalConfigStore").unwrap();
        assert_eq!(
            store
                .get("friends")
                .unwrap()
                .get("SignIntoFriends")
                .unwrap()
                .text(),
            Some("1")
        );
        assert_eq!(
            store
                .get("friends")
                .unwrap()
                .get("PersonaStateDesired")
                .unwrap()
                .text(),
            Some("7")
        );
        assert_eq!(
            store
                .get("system")
                .unwrap()
                .get("EnableGameOverlay")
                .unwrap()
                .text(),
            Some("1")
        );
        let prefs = store
            .get("WebStorage")
            .unwrap()
            .get("FriendStoreLocalPrefs_39734273")
            .unwrap()
            .text()
            .unwrap();
        assert!(prefs.contains("\"ePersonaState\":7"));
    }

    #[test]
    fn demote_clears_every_recent_flag() {
        let mut tree = vdf::parse("\"users\"\n{\n\t\"76561198000000001\"\n\t{\n\t\t\"MostRecent\"\t\t\"1\"\n\t}\n\t\"76561198000000002\"\n\t{\n\t\t\"MostRecent\"\t\t\"1\"\n\t}\n}\n").unwrap();
        demote_everyone(&mut tree);
        for (_, node) in tree.get("users").unwrap().pairs() {
            assert_eq!(node.get("MostRecent").unwrap().text(), Some("0"));
        }
    }
}
