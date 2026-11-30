use crate::zapret::ZapretHelper;
use regex::Regex;
use std::fs;
use std::io::Write;
use std::net::{Ipv4Addr, SocketAddr, UdpSocket};
use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
use blake2::{Blake2s256, Digest};
use chacha20poly1305::{aead::{Aead, Payload}, ChaCha20Poly1305, Nonce};
use x25519_dalek::{PublicKey, StaticSecret};

use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::Command;
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

pub const WARP_PREFIXES: &[(u8, u8, u8)] = &[(188, 114, 96), (188, 114, 97), (188, 114, 98), (188, 114, 99), (162, 159, 192), (162, 159, 193), (162, 159, 195)];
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
            let ep = Self::find_best_endpoint(None, None).map(|(_, e)| e).unwrap_or_else(|| format!("{}:2408", ip));
            return Some((rtt, ep));
        }
        None
    }

    fn b2s(inputs: &[&[u8]]) -> [u8; 32] {
        let mut h = Blake2s256::new();
        for inp in inputs {
            h.update(inp);
        }
        h.finalize().into()
    }

    fn hmac_b2s(key: &[u8], data: &[u8]) -> [u8; 32] {
        let mut k_pad = [0u8; 64];
        if key.len() > 64 {
            k_pad[..32].copy_from_slice(&Self::b2s(&[key]));
        } else {
            k_pad[..key.len()].copy_from_slice(key);
        }
        let mut ipad = [0x36u8; 64];
        let mut opad = [0x5cu8; 64];
        for i in 0..64 {
            ipad[i] ^= k_pad[i];
            opad[i] ^= k_pad[i];
        }
        let inner = Self::b2s(&[&ipad, data]);
        Self::b2s(&[&opad, &inner])
    }

    fn kdf2(key: &[u8], input: &[u8]) -> ([u8; 32], [u8; 32]) {
        let prk = Self::hmac_b2s(key, input);
        let t1 = Self::hmac_b2s(&prk, &[0x01]);
        let mut in2 = [0u8; 33];
        in2[..32].copy_from_slice(&t1);
        *in2.last_mut().unwrap() = 0x02;
        let t2 = Self::hmac_b2s(&prk, &in2);
        (t1, t2)
    }

    fn build_wg_handshake_packet(client_priv_b64: Option<&str>) -> Option<[u8; 148]> {
        let peer_pub_bytes = B64.decode("bmXOC+F1FxEMF9dyiK2H5/1SUtzH0JuVo51h2wPfgyo=").ok()?;
        let peer_pub_arr: [u8; 32] = peer_pub_bytes.try_into().ok()?;
        let peer_pub = PublicKey::from(peer_pub_arr);

        let mut rnd = [0u8; 68];
        read_urandom(&mut rnd);

        let mut sk_bytes = [0u8; 32];
        if let Some(b64) = client_priv_b64 {
            if let Ok(dec) = B64.decode(b64.trim()) {
                if dec.len() == 32 {
                    sk_bytes.copy_from_slice(&dec);
                } else {
                    sk_bytes.copy_from_slice(&rnd[..32]);
                }
            } else {
                sk_bytes.copy_from_slice(&rnd[..32]);
            }
        } else {
            sk_bytes.copy_from_slice(&rnd[..32]);
        }
        let static_sk = StaticSecret::from(sk_bytes);
        let static_pub = PublicKey::from(&static_sk);

        let mut eph_bytes = [0u8; 32];
        eph_bytes.copy_from_slice(&rnd[32..64]);
        let eph_sk = StaticSecret::from(eph_bytes);
        let eph_pub = PublicKey::from(&eph_sk);

        // WireGuard Whitepaper Section 5.4.2: Noise_IKpsk2_25519_ChaChaPoly_BLAKE2s
        let construction = b"Noise_IKpsk2_25519_ChaChaPoly_BLAKE2s";
        let identifier = b"WireGuard v1 zx2c4 Jason@zx2c4.com";
        let mut ck = Self::b2s(&[construction]);
        let mut hash = Self::b2s(&[&ck, identifier]);
        hash = Self::b2s(&[&hash, peer_pub.as_bytes()]);

        // Mix ephemeral public key (e)
        ck = Self::hmac_b2s(&ck, eph_pub.as_bytes());
        ck = Self::hmac_b2s(&ck, &[0x01]);
        hash = Self::b2s(&[&hash, eph_pub.as_bytes()]);

        // Mix DH(e, s_remote) -> (ck1, k1)
        let dh1 = eph_sk.diffie_hellman(&peer_pub);
        let (ck1, k1) = Self::kdf2(&ck, dh1.as_bytes());
        ck = ck1;

        // Encrypt static public key with k1
        let nonce0 = Nonce::from([0u8; 12]);
        let enc_static = ChaCha20Poly1305::new((&k1).into())
            .encrypt(&nonce0, Payload { msg: static_pub.as_bytes(), aad: &hash })
            .ok()?;
        hash = Self::b2s(&[&hash, &enc_static]);

        // Mix DH(s_local, s_remote) -> (ck2, k2)
        let dh2 = static_sk.diffie_hellman(&peer_pub);
        let (_ck2, k2) = Self::kdf2(&ck, dh2.as_bytes());

        // Encrypt 12-byte TAI64N timestamp directly with k2
        let secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs()
            .wrapping_add(0x400000000000000a);
        let mut tai = [0u8; 12];
        tai[..8].copy_from_slice(&secs.to_be_bytes());
        let enc_ts = ChaCha20Poly1305::new((&k2).into())
            .encrypt(&nonce0, Payload { msg: &tai, aad: &hash })
            .ok()?;

        let mut pkt = [0u8; 148];
        *pkt.first_mut().unwrap() = 1;
        pkt[4..8].copy_from_slice(&rnd[64..68]);
        pkt[8..40].copy_from_slice(eph_pub.as_bytes());
        pkt[40..88].copy_from_slice(&enc_static);
        pkt[88..116].copy_from_slice(&enc_ts);

        let mac1_key = Self::b2s(&[b"mac1----", peer_pub.as_bytes()]);
        use blake2::digest::{Mac, KeyInit as MacKeyInit};
        type Blake2sMac128 = blake2::Blake2sMac<blake2::digest::consts::U16>;
        let mut mac = <Blake2sMac128 as MacKeyInit>::new_from_slice(&mac1_key).ok()?;
        mac.update(&pkt[..116]);
        let mac1 = mac.finalize().into_bytes();
        pkt[116..132].copy_from_slice(&mac1);
        Some(pkt)
    }

    pub fn probe_endpoint_with_key(ep: &str, client_priv_b64: Option<&str>) -> Option<u32> {
        let addr: SocketAddr = ep.parse().ok()?;
        let pkt = Self::build_wg_handshake_packet(client_priv_b64)?;
        let sock = UdpSocket::bind("0.0.0.0:0").ok()?;
        sock.set_read_timeout(Some(Duration::from_millis(850))).ok()?;
        sock.set_write_timeout(Some(Duration::from_millis(850))).ok()?;

        let t0 = Instant::now();
        sock.send_to(&pkt, addr).ok()?;

        let mut buf = [0u8; 256];
        let n = sock.recv(&mut buf).ok()?;
        if n == 92 && buf.first() == Some(&2) {
            Some(t0.elapsed().as_millis().max(1) as u32)
        } else {
            None
        }
    }

    // Этап 2: стресс-проверка 3 повторными рукопожатиями с 1280-байтными пакетами против ТСПУ-шейпинга
    fn verify_anti_throttling(ep: &str, client_priv_b64: Option<&str>) -> Option<u32> {
        let addr: SocketAddr = ep.parse().ok()?;
        let mut total_rtt = 0u32;
        let mut ok_count = 0u32;
        for _ in 0..3 {
            let sock = UdpSocket::bind("0.0.0.0:0").ok()?;
            sock.set_read_timeout(Some(Duration::from_millis(850))).ok()?;
            let pkt = Self::build_wg_handshake_packet(client_priv_b64)?;
            let _ = sock.send_to(&[0x33u8; 1280], addr);
            let _ = sock.send_to(&[0x77u8; 1280], addr);
            let t0 = Instant::now();
            if sock.send_to(&pkt, addr).is_ok() {
                let mut buf = [0u8; 256];
                if let Ok(n) = sock.recv(&mut buf) {
                    if n == 92 && buf.first() == Some(&2) {
                        total_rtt += t0.elapsed().as_millis().max(1) as u32;
                        ok_count += 1;
                    }
                }
            }
            thread::sleep(Duration::from_millis(35));
        }
        if ok_count == 3 {
            Some(total_rtt / 3)
        } else {
            None
        }
    }

    pub fn find_best_endpoint(client_priv_b64: Option<&str>, exclude_ep: Option<&str>) -> Option<(u32, String)> {
        let high_ports = [8886u16, 8854, 8742, 8319, 7559, 7156, 4500, 1074, 894, 859];
        let mut rnd = [0u8; 256];
        read_urandom(&mut rnd);
        let mut candidates = vec![
            "188.114.96.2:8886".to_string(),
            "188.114.96.3:8886".to_string(),
            "188.114.97.2:8886".to_string(),
        ];
        for i in 0..45 {
            let &(a, b, c) = WARP_PREFIXES.get((rnd[i * 3] as usize) % WARP_PREFIXES.len()).unwrap_or(&(188, 114, 96));
            let host = (rnd[i * 3 + 1] % 253) + 1;
            let port = if i < 32 {
                high_ports[(rnd[i * 3 + 2] as usize) % high_ports.len()]
            } else {
                *WARP_PORTS.get((rnd[i * 3 + 2] as usize) % WARP_PORTS.len()).unwrap_or(&8886)
            };
            let ep = format!("{}:{}", Ipv4Addr::new(a, b, c, host), port);
            if !candidates.contains(&ep) {
                candidates.push(ep);
            }
        }

        // Этап 1: сканируем батчами по 8 потоков с паузой 40 мс, чтобы не триггерить анти-флуд ТСПУ/Cloudflare
        let key_owned = client_priv_b64.map(|s| s.to_string());
        let mut passed: Vec<(u32, String)> = Vec::new();
        for chunk in candidates.chunks(8) {
            let (tx, rx) = mpsc::channel();
            for ep in chunk {
                let tx_c = tx.clone();
                let k_c = key_owned.clone();
                let ep_c = ep.clone();
                thread::spawn(move || {
                    if let Some(rtt) = Self::probe_endpoint_with_key(&ep_c, k_c.as_deref()) {
                        let _ = tx_c.send((rtt, ep_c));
                    }
                });
            }
            drop(tx);
            passed.extend(rx.into_iter());
            thread::sleep(Duration::from_millis(40));
        }

        if passed.is_empty() {
            return None;
        }
        passed.sort_by_key(|(rtt, _)| *rtt);

        if let Some(ex) = exclude_ep {
            let without_ex: Vec<(u32, String)> = passed.iter().filter(|(_, ep)| ep != ex).cloned().collect();
            if !without_ex.is_empty() {
                passed = without_ex;
            }
        }

        // Этап 2: анти-шейпинг тест для топ-5 кандидатов
        let mut best: Option<(u32, String)> = None;
        for (_, ep) in passed.into_iter().take(5) {
            if let Some(avg_rtt) = Self::verify_anti_throttling(&ep, client_priv_b64) {
                if best.as_ref().map_or(true, |(b, _)| avg_rtt < *b) {
                    best = Some((avg_rtt, ep));
                }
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
        let ep = Self::find_best_endpoint(Some(&priv_key), None).map(|(_, e)| e).unwrap_or_else(|| "188.114.96.2:8886".into());
        Ok(format!("[Interface]\nPrivateKey = {}\nAddress = {}/32, {}/128\nDNS = 1.1.1.1, 1.0.0.1\nMTU = 1280\nJc = 4\nJmin = 40\nJmax = 70\nS1 = 0\nS2 = 0\nH1 = 1\nH2 = 2\nH3 = 3\nH4 = 4\n\n[Peer]\nPublicKey = {}\nAllowedIPs = 0.0.0.0/0, ::/0\nEndpoint = {}\nPersistentKeepalive = 25\n", priv_key, v4, v6, peer_pub, ep))
    }
}
