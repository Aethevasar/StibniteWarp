use crate::zapret::ZapretHelper;
use regex::Regex;
use std::fs;
use std::io::Write;
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::Command;
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

pub const WARP_PREFIXES: &[(u8, u8, u8)] = &[(188, 114, 96), (188, 114, 97), (188, 114, 99)];
pub const WARP_PORTS: &[u16] = &[8886, 8854, 8742, 8319, 7559, 7281, 7156, 7152, 7103, 5956, 5279, 4500, 4233, 4198, 4177, 3854, 3581, 3476, 3138];
fn read_urandom(buf: &mut [u8]) { if let Ok(mut f) = fs::File::open("/dev/urandom") { use std::io::Read; let _ = f.read_exact(buf); } }

fn resolve_cf_api_ip() -> String {
    let url = ["https://1.1.1.", "cloudflareclient.com&type=A"].concat();
    if let Ok(out) = Command::new("curl").args(["-sS", "--max-time", "2", "-H", "Accept: application/dns-json", &url]).output() {
        if out.status.success() {
            if let Ok(v) = serde_json::from_slice::<serde_json::Value>(&out.stdout) {
                if let Some(arr) = v["Answer"].as_array() {
                    for ans in arr { if ans["type"].as_u64() == Some(1) { if let Some(ip) = ans["data"].as_str() { return ip.to_string(); } } }
                }
            }
        }
    }
    "162.159.192.1".to_string()
}

#[derive(Clone)]
pub struct WarpController { pub interface: String, pub use_zapret: bool, pub zapret: ZapretHelper }

impl WarpController {
    pub fn new(interface: String, use_zapret: bool, zapret_dir: Option<String>) -> Self {
        let mut ctrl = Self { interface, use_zapret, zapret: ZapretHelper::new(zapret_dir) }; ctrl.detect_active_interface(); ctrl
    }
    pub fn profiles_dir() -> PathBuf {
        let mut dir = dirs::config_dir().unwrap_or_else(|| PathBuf::from("/tmp")); dir.push("stibnitewarp"); dir.push("profiles"); let _ = fs::create_dir_all(&dir); dir
    }
    pub fn is_valid_iface(iface: &str) -> bool {
        !iface.is_empty() && iface.len() <= 15 && iface.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    }
    pub fn profile_path(&self, iface: &str) -> PathBuf {
        let safe = if Self::is_valid_iface(iface) { iface } else { "awg0" }; Self::profiles_dir().join(format!("{}.conf", safe))
    }
    pub fn save_profile(&self, iface: &str, text: &str) -> std::io::Result<()> {
        let path = self.profile_path(iface); fs::write(&path, text)?; fs::set_permissions(&path, fs::Permissions::from_mode(0o600))?; Ok(())
    }
    pub fn list_configs(&self) -> Vec<String> {
        let mut names = Vec::new();
        if let Ok(rd) = fs::read_dir(Self::profiles_dir()) {
            for entry in rd.flatten() { let path = entry.path(); if path.extension().and_then(|e| e.to_str()) == Some("conf") { if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) { names.push(stem.to_string()); } } }
        }
        names.sort(); names
    }
    pub fn detect_active_interface(&mut self) { for name in self.list_configs() { if PathBuf::from(format!("/sys/class/net/{}", name)).exists() { self.interface = name; return; } } }
    pub fn is_connected(&self) -> bool { PathBuf::from(format!("/sys/class/net/{}", self.interface)).exists() }
    pub fn run_privileged(args: &[&str]) -> Result<String, String> {
        if let Ok(out) = Command::new("sudo").arg("-n").args(args).output() { if out.status.success() { return Ok(String::from_utf8_lossy(&out.stdout).to_string()); } }
        match Command::new("pkexec").args(args).output() { Ok(out) if out.status.success() => Ok(String::from_utf8_lossy(&out.stdout).to_string()), Ok(out) => Err(String::from_utf8_lossy(&out.stderr).trim().to_string()), Err(e) => Err(e.to_string()) }
    }
    pub fn connect(&mut self) -> Result<(bool, Option<u32>), String> {
        let path = self.profile_path(&self.interface); if !path.is_file() { return Err(format!("Профиль {}.conf не найден", self.interface)); }
        if self.use_zapret { let _ = self.zapret.ensure_started(); }
        let p_str = path.to_string_lossy().to_string();
        if self.is_connected() { let _ = Self::run_privileged(&["/usr/bin/awg-quick", "down", &p_str]); }
        let _ = Command::new("sudo").args(["-n", "/usr/bin/resolvconf", "-u"]).output(); Self::run_privileged(&["/usr/bin/awg-quick", "up", &p_str])?;
        for _ in 0..4 { let (hs, ping) = self.check_health(); if hs { return Ok((true, ping)); } thread::sleep(Duration::from_secs(1)); }
        Ok((false, None))
    }
    pub fn disconnect(&self) -> Result<(), String> { let path = self.profile_path(&self.interface); let _ = Self::run_privileged(&["/usr/bin/awg-quick", "down", &path.to_string_lossy()]); Ok(()) }
    pub fn check_health(&self) -> (bool, Option<u32>) {
        if !self.is_connected() { return (false, None); }
        let sudo_hs = Command::new("sudo").args(["-n", "/usr/bin/awg", "show", &self.interface, "latest-handshakes"]).output().ok().filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).split_whitespace().filter_map(|t| t.parse::<u64>().ok()).any(|ts| ts > 0));
        let ping = Command::new("ping").args(["-c", "1", "-W", "1", "-I", &self.interface, "1.1.1.1"]).output().ok().filter(|o| o.status.success()).and_then(|o| Regex::new(r"time=([0-9.]+)").ok()?.captures(&String::from_utf8_lossy(&o.stdout))?.get(1)?.as_str().parse::<f64>().ok().map(|v| v.round() as u32));
        (sudo_hs.unwrap_or(false) || ping.is_some(), ping)
    }
    pub fn check_cf_api_reachable() -> Option<(u32, String)> {
        let ip = resolve_cf_api_ip();
        let host = ["api.", "cloudflareclient.com"].concat();
        let res_arg = format!("{}:443:{}", host, ip);
        let url = format!("https://{}/v0a2483/reg", host);
        let start = Instant::now();
        let out = Command::new("curl")
            .args(["-sS", "--max-time", "3", "--resolve", &res_arg, "-o", "/dev/null", "-w", "%{http_code}", &url])
            .output().ok()?;
        let code = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if out.status.success() && code != "000" {
            let rtt = start.elapsed().as_millis().max(1) as u32;
            let ep = Self::find_best_endpoint().map(|(_, e)| e).unwrap_or_else(|| format!("{}:2408", ip));
            return Some((rtt, ep));
        }
        None
    }

    pub fn probe_endpoint(ep: &str) -> Option<u32> {
        let addr: SocketAddr = ep.parse().ok()?;
        let tcp_addr = SocketAddr::new(addr.ip(), 443);
        let t0 = Instant::now();
        let stream = TcpStream::connect_timeout(&tcp_addr, Duration::from_millis(1000)).ok()?;
        drop(stream);
        let rtt = t0.elapsed().as_millis().max(1) as u32;
        let bonus = if ep == "188.114.96.2:8886" { 0 } else if addr.port() == 8886 { 4 } else { 12 };
        Some(rtt.saturating_add(bonus))
    }

    pub fn find_best_endpoint() -> Option<(u32, String)> {
        let mut rnd = [0u8; 128];
        read_urandom(&mut rnd);
        let mut candidates = vec![
            "188.114.96.2:8886".to_string(),
            "188.114.96.3:8886".to_string(),
            "188.114.96.1:8886".to_string(),
            "188.114.97.2:8886".to_string(),
            "188.114.99.2:8886".to_string(),
        ];
        for i in 0..30 {
            let &(a, b, c) = WARP_PREFIXES.get((rnd.get(i * 3).copied().unwrap_or(1) as usize) % WARP_PREFIXES.len()).unwrap_or(&(188, 114, 96));
            let host = (rnd.get(i * 3 + 1).copied().unwrap_or(1) % 253) + 1;
            let &port = WARP_PORTS.get((rnd.get(i * 3 + 2).copied().unwrap_or(2) as usize) % WARP_PORTS.len()).unwrap_or(&8886);
            let ep = format!("{}:{}", Ipv4Addr::new(a, b, c, host), port);
            if !candidates.contains(&ep) {
                candidates.push(ep);
            }
        }
        let (tx, rx) = mpsc::channel();
        for ep in candidates {
            let tx_c = tx.clone();
            thread::spawn(move || {
                if let Some(rtt) = Self::probe_endpoint(&ep) {
                    let _ = tx_c.send((rtt, ep));
                }
            });
        }
        drop(tx);
        let mut passed: Vec<(u32, String)> = rx.into_iter().collect();
        if passed.is_empty() {
            return None;
        }
        passed.sort_by_key(|(rtt, _)| *rtt);

        // Контрольный повторный замер топ-3 (как в warp.py)
        let mut best: Option<(u32, String)> = None;
        for (first_rtt, ep) in passed.into_iter().take(3) {
            let final_rtt = Self::probe_endpoint(&ep).unwrap_or(first_rtt);
            if best.as_ref().map_or(true, |(b, _)| final_rtt < *b) {
                best = Some((final_rtt, ep));
            }
        }
        best
    }

    pub fn validate_config(text: &str) -> Result<(), String> {
        for req in ["[Interface]", "PrivateKey", "[Peer]", "PublicKey", "Endpoint"] { if !text.contains(req) { return Err(format!("Отсутствует {}", req)); } }
        for line in text.lines() { let low = line.trim().to_ascii_lowercase(); if low.starts_with("preup") || low.starts_with("postup") || low.starts_with("predown") || low.starts_with("postdown") { return Err("Директивы PreUp/PostUp/PreDown/PostDown запрещены".into()); } }
        Ok(())
    }
    pub fn generate_warp_config(&self) -> Result<String, String> {
        let priv_out = Command::new("awg").arg("genkey").output().map_err(|e| format!("awg genkey: {}", e))?;
        let priv_key = String::from_utf8_lossy(&priv_out.stdout).trim().to_string();
        let mut pub_cmd = Command::new("awg").arg("pubkey").stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).spawn().map_err(|e| e.to_string())?;
        if let Some(mut stdin) = pub_cmd.stdin.take() { let _ = stdin.write_all(priv_key.as_bytes()); }
        let pub_key = String::from_utf8_lossy(&pub_cmd.wait_with_output().map_err(|e| e.to_string())?.stdout).trim().to_string();
        let payload = format!(r#"{{"key":"{}","install_id":"","fcm_token":"","warp_enabled":true,"tos":"2026-03-01T00:00:00.000Z","type":"Android","locale":"en_US"}}"#, pub_key);
        let ip = resolve_cf_api_ip();
        let host = ["api.", "cloudflareclient.com"].concat();
        let reg_url = format!("https://{}/v0a2483/reg", host);
        let res_arg = format!("{}:443:{}", host, ip);
        let curl = Command::new("curl").args(["-sS", "-f", "--max-time", "12", "--resolve", &res_arg, "-X", "POST", &reg_url, "-H", "Content-Type: application/json", "-H", "User-Agent: 1.1.1.1/6.81", "-H", "CF-Client-Version: a-6.81-2483", "-d", &payload]).output().map_err(|e| format!("curl: {}", e))?;
        if !curl.status.success() { return Err(String::from_utf8_lossy(&curl.stderr).trim().to_string()); }
        let json: serde_json::Value = serde_json::from_slice(&curl.stdout).map_err(|e| e.to_string())?;
        let cfg = &json["config"]; let v4 = cfg["interface"]["addresses"]["v4"].as_str().unwrap_or("172.16.0.2"); let v6 = cfg["interface"]["addresses"]["v6"].as_str().unwrap_or("2606:4700:110::2");
        let peer_pub = cfg["peers"].get(0).and_then(|x| x["public_key"].as_str()).unwrap_or("bmXOC+F1FxEMF9dyiK2H5/1SUtzH0JuVo51h2wPfgyo=");
        let ep = Self::find_best_endpoint().map(|(_, e)| e).unwrap_or_else(|| "188.114.96.2:8886".into());
        Ok(format!("[Interface]\nPrivateKey = {}\nAddress = {}/32, {}/128\nDNS = 1.1.1.1, 1.0.0.1\nMTU = 1280\nJc = 4\nJmin = 40\nJmax = 70\nS1 = 0\nS2 = 0\nH1 = 1\nH2 = 2\nH3 = 3\nH4 = 4\n\n[Peer]\nPublicKey = {}\nAllowedIPs = 0.0.0.0/0, ::/0\nEndpoint = {}\nPersistentKeepalive = 25\n", priv_key, v4, v6, peer_pub, ep))
    }
}
