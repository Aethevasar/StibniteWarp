use std::os::unix::fs::MetadataExt;
use std::io::{BufRead, BufReader};
use std::process::Stdio;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;
use std::time::Duration;

#[derive(Clone, PartialEq)]
pub enum ZapretKind {
    DiscordYoutube,
    SystemOpt,
}

#[derive(Clone)]
pub struct ZapretHelper {
    pub base_dir: Option<PathBuf>,
    pub kind: Option<ZapretKind>,
}

impl ZapretHelper {
    pub fn new(saved_dir: Option<String>) -> Self {
        let (base_dir, kind) = Self::find_install_dir(saved_dir);
        Self { base_dir, kind }
    }

    pub fn detect_kind(path: &Path) -> Option<ZapretKind> {
        if !path.is_dir() { return None; }
        if path.join("service.sh").is_file() && (path.join("zapret-latest").is_dir() || path.join("custom-strategies").is_dir()) {
            return Some(ZapretKind::DiscordYoutube);
        }
        if path.join("nfq").is_dir() || path.join("init.d").is_dir() || path.join("config").is_file() {
            return Some(ZapretKind::SystemOpt);
        }
        None
    }

    pub fn find_install_dir(saved: Option<String>) -> (Option<PathBuf>, Option<ZapretKind>) {
        if let Some(s) = saved {
            let p = PathBuf::from(s);
            if let Some(k) = Self::detect_kind(&p) { return (Some(p), Some(k)); }
        }
        for svc in ["zapret_discord_youtube.service", "zapret.service"] {
            if let Ok(out) = Command::new("systemctl").args(["show", "-p", "WorkingDirectory", svc]).output() {
                if let Some((_, wd)) = String::from_utf8_lossy(&out.stdout).split_once("WorkingDirectory=") {
                    let p = PathBuf::from(wd.trim());
                    if let Some(k) = Self::detect_kind(&p) { return (Some(p), Some(k)); }
                }
            }
        }
        let mut roots = vec![PathBuf::from("/opt/zapret"), PathBuf::from("/opt"), PathBuf::from("/usr/local/share")];
        if let Some(home) = dirs::home_dir() { roots.insert(0, home); }
        for root in roots {
            if let Some(k) = Self::detect_kind(&root) { return (Some(root), Some(k)); }
            let Ok(entries) = fs::read_dir(&root) else { continue };
            for entry in entries.flatten() {
                let p = entry.path();
                if p.file_name().and_then(|n| n.to_str()).map(|s| s.starts_with(".")).unwrap_or(true) { continue; }
                if let Some(k) = Self::detect_kind(&p) { return (Some(p), Some(k)); }
                if let Ok(subs) = fs::read_dir(&p) {
                    for sub in subs.flatten() {
                        if let Some(k) = Self::detect_kind(&sub.path()) { return (Some(sub.path()), Some(k)); }
                    }
                }
            }
        }
        (None, None)
    }

    pub fn is_service_active(&self) -> bool {
        let nfq_up = Command::new("pgrep").args(["-x", "nfqws"]).output().map(|o| o.status.success()).unwrap_or(false);
        if nfq_up { return true; }
        for svc in ["zapret_discord_youtube.service", "zapret.service"] {
            let active = Command::new("systemctl").args(["is-active", svc]).output().map(|o| String::from_utf8_lossy(&o.stdout).trim() == "active").unwrap_or(false);
            if active { return true; }
        }
        false
    }

    fn run_priv(args: &[&str]) -> Result<String, String> {
        if let Ok(o) = Command::new("sudo").arg("-n").args(args).output() {
            if o.status.success() { return Ok(String::from_utf8_lossy(&o.stdout).trim().to_string()); }
        }
        match Command::new("pkexec").args(args).output() {
            Ok(o) if o.status.success() => Ok(String::from_utf8_lossy(&o.stdout).trim().to_string()),
            Ok(o) => { let err = String::from_utf8_lossy(&o.stderr).trim().to_string(); let out = String::from_utf8_lossy(&o.stdout).trim().to_string(); Err(if !err.is_empty() { err } else { out }) },
            Err(e) => Err(e.to_string()),
        }
    }

    pub fn get_current_strategy(&self) -> Option<String> {
        let dir = self.base_dir.as_ref()?;
        if self.kind != Some(ZapretKind::DiscordYoutube) { return None; }
        let out = Command::new(dir.join("service.sh")).args(["config", "show"]).current_dir(dir).output().ok()?;
        for line in String::from_utf8_lossy(&out.stdout).lines() {
            if let Some((_, val)) = line.trim().split_once("strategy=") {
                let s = val.trim(); if !s.is_empty() { return Some(s.to_string()); }
            }
        }
        None
    }

    pub fn ensure_started(&mut self) -> bool {
        if self.base_dir.is_none() { let (d, k) = Self::find_install_dir(None); self.base_dir = d; self.kind = k; }
        if self.is_service_active() { return true; }
        let ok = match (&self.base_dir, &self.kind) {
            (Some(dir), Some(ZapretKind::DiscordYoutube)) => Self::run_priv(&[dir.join("service.sh").to_str().unwrap_or(""), "service", "start"]).is_ok(),
            (_, Some(ZapretKind::SystemOpt)) => Self::run_priv(&["/usr/bin/systemctl", "start", "zapret.service"]).is_ok(),
            _ => Self::run_priv(&["/usr/bin/systemctl", "start", "zapret_discord_youtube.service"]).is_ok() || Self::run_priv(&["/usr/bin/systemctl", "start", "zapret.service"]).is_ok(),
        };
        thread::sleep(Duration::from_millis(800)); ok
    }

    pub fn list_strategies(&self) -> Vec<String> {
        let Some(ref dir) = self.base_dir else { return vec![] };
        if self.kind != Some(ZapretKind::DiscordYoutube) { return vec![]; }
        let mut out = Vec::new();
        for sub in ["custom-strategies", "zapret-latest"] {
            let Ok(rd) = fs::read_dir(dir.join(sub)) else { continue };
            for entry in rd.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                if name.starts_with("general") && name.ends_with(".bat") && !out.contains(&name) { out.push(name); }
            }
        }
        out.sort(); out
    }

    pub fn run_worker_loop(&mut self) -> Result<String, String> {
        let Some(ref dir) = self.base_dir.clone() else { return Err("Каталог zapret не найден".into()); };
        let caller_uid = std::env::var("PKEXEC_UID").ok().and_then(|s| s.parse::<u32>().ok());
        if let Ok(meta) = fs::metadata(dir.join("service.sh")) {
            let uid = meta.uid();
            if uid != 0 && Some(uid) != caller_uid {
                return Err("Небезопасный владелец service.sh".into());
            }
        }
        if self.kind == Some(ZapretKind::SystemOpt) {
            println!("Перезапускаем системный zapret.service...");
            let _ = Command::new("/usr/bin/systemctl").args(["restart", "zapret.service"]).status();
            thread::sleep(Duration::from_millis(1200));
            return match crate::warp::WarpController::check_cf_api_reachable() {
                Some((rtt, ep)) => Ok(format!("Системный zapret активен ({} -> {} мс)", ep, rtt)),
                None => Err("Системный zapret не пробил соединение с Cloudflare".into()),
            };
        }
        let strats = self.list_strategies();
        if strats.is_empty() { return Err("Стратегии general*.bat не найдены".into()); }
        let cur_strat = self.get_current_strategy();
        let orig_strat = cur_strat.clone();
        let mut ordered = vec!["general_alt6.bat".to_string(), "general_alt3.bat".to_string(), "general.bat".to_string(), "general_nix1.bat".to_string()];
        for s in &strats { if !ordered.contains(s) { ordered.push(s.clone()); } }
        let filtered: Vec<String> = ordered.into_iter().filter(|b| strats.contains(b) && Some(b) != cur_strat.as_ref()).collect();
        let svc = dir.join("service.sh");
        for (idx, bat) in filtered.iter().enumerate() {
            println!("[{}/{}] Переключаем на {}...", idx + 1, filtered.len(), bat);
            let _ = Command::new(&svc).args(["config", "set", bat, "-gt", "-gu", "--norestart"]).current_dir(dir).status();
            let _ = Command::new("/usr/bin/systemctl").args(["restart", "zapret_discord_youtube.service"]).status();
            thread::sleep(Duration::from_millis(1200));
            println!("  -> Проверяем доступность Cloudflare WARP API и пула...");
            if let Some((rtt, ep)) = crate::warp::WarpController::check_cf_api_reachable() {
                let ok_msg = format!("Подобрана {} ({} -> {} мс)", bat, ep, rtt);
                println!("  -> УСПЕХ: {}", ok_msg);
                return Ok(ok_msg);
            } else {
                println!("  -> Cloudflare API не пробит, пробуем следующую...");
            }
        }
        if let Some(ref orig) = orig_strat { let _ = Command::new(&svc).args(["config", "set", orig, "-gt", "-gu", "--norestart"]).current_dir(dir).status(); let _ = Command::new("/usr/bin/systemctl").args(["restart", "zapret_discord_youtube.service"]).status(); }
        Err("Ни одна стратегия zapret не пробила соединение с Cloudflare".into())
    }

    pub fn auto_tune_for_warp<F>(&mut self, mut on_log: F) -> Result<String, String> where F: FnMut(&str) {
        if self.base_dir.is_none() { let (d, k) = Self::find_install_dir(None); self.base_dir = d; self.kind = k; }
        let Some(ref dir) = self.base_dir.clone() else { return Err("Каталог zapret не найден. Укажите его вручную.".into()); };
        on_log(&format!("Каталог zapret: {}", dir.display()));
        if let Some(cur) = self.get_current_strategy() {
            on_log(&format!("Текущая стратегия: {} — проверяем...", cur));
            if self.is_service_active() {
                if let Some((rtt, ep)) = crate::warp::WarpController::check_cf_api_reachable() {
                    let ok_msg = format!("Рабочая {} ({} -> {} мс)", cur, ep, rtt);
                    on_log(&format!("  -> УСПЕХ: {}", ok_msg));
                    return Ok(ok_msg);
                }
            }
        }
        on_log("Запрашиваем права администратора (1 раз на весь подбор)...");
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let mut child = Command::new("pkexec")
            .args([exe.to_str().unwrap_or("stibnitewarp"), "--tune-worker", dir.to_str().unwrap_or("")])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("Ошибка запуска pkexec: {}", e))?;
        let mut last_ok: Option<String> = None;
        if let Some(stdout) = child.stdout.take() {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                if let Some(res) = line.strip_prefix("RESULT_OK:") {
                    last_ok = Some(res.to_string());
                } else if let Some(err) = line.strip_prefix("RESULT_ERR:") {
                    let _ = child.wait();
                    return Err(err.to_string());
                } else {
                    on_log(&line);
                }
            }
        }
        let status = child.wait().map_err(|e| e.to_string())?;
        if let Some(ok) = last_ok { return Ok(ok); }
        if !status.success() { return Err("Автоподбор отменён пользователем".into()); }
        Err("Подбор завершился без результата".into())
    }
}
