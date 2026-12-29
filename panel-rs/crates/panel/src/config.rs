//! Environment-derived configuration (mirrors panel.py's paths/consts block).

use std::collections::HashSet;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct Config {
    /// LLMNPU_ROOT — WSL-side root (run/, panel/, logs reference).
    pub root: PathBuf,
    /// LLMNPU_WIN_ROOT — Windows-side root (models/, llama.cpp/, logs/).
    pub win_root: PathBuf,
    pub port: u16,
    pub webui_port: u16,
    pub gpu_port: u16,
    pub cpu_port: u16,
    pub npu_port: u16,
    pub decide_port: u16,
    /// DNS-rebinding allowlist, lowercase, e.g. "127.0.0.1:8188".
    pub allowed_hosts: HashSet<String>,
}

fn env_u16(name: &str, default: u16) -> u16 {
    std::env::var(name)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

/// panel.py `_detect_win_root`: explicit env, then scan C:\Users\*\llmnpu,
/// then fall back to the WSL root (no C: mount).
fn detect_win_root(root: &Path) -> PathBuf {
    if let Ok(v) = std::env::var("LLMNPU_WIN_ROOT")
        && !v.is_empty()
    {
        return PathBuf::from(v);
    }
    let users = Path::new("/mnt/c/Users");
    if users.is_dir() {
        if let Ok(rd) = std::fs::read_dir(users) {
            let mut hits: Vec<PathBuf> = rd
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.is_dir() && p.join("llmnpu").is_dir())
                .collect();
            hits.sort();
            if let Some(first) = hits.into_iter().next() {
                return first.join("llmnpu");
            }
        }
        let user = std::env::var("USER").unwrap_or_default();
        return users.join(user).join("llmnpu");
    }
    root.to_path_buf()
}

impl Config {
    pub fn from_env() -> Self {
        let home = std::env::var("HOME").unwrap_or_else(|_| "/root".into());
        let root = std::env::var("LLMNPU_ROOT")
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from(&home).join("llmnpu"));
        let root = root.canonicalize().unwrap_or(root);
        let win_root = detect_win_root(&root);
        let port = env_u16("LLMNPU_PANEL_PORT", 8188);
        let allowed_hosts = [
            format!("127.0.0.1:{port}"),
            format!("localhost:{port}"),
            format!("[::1]:{port}"),
        ]
        .into_iter()
        .collect();
        Config {
            root,
            win_root,
            port,
            webui_port: env_u16("LLMNPU_WEBUI_PORT", 3000),
            gpu_port: env_u16("LLMNPU_GPU_PORT", 8081),
            cpu_port: env_u16("LLMNPU_CPU_PORT", 8082),
            npu_port: env_u16("LLMNPU_NPU_PORT", 18181),
            decide_port: 18182,
            allowed_hosts,
        }
    }

    pub fn panel_dir(&self) -> PathBuf {
        self.root.join("panel")
    }
    pub fn run_dir(&self) -> PathBuf {
        self.root.join("run")
    }
    pub fn models_dir(&self) -> PathBuf {
        self.win_root.join("models")
    }
    pub fn jobs_file(&self) -> PathBuf {
        self.run_dir().join("jobs.json")
    }
    pub fn gpu_log(&self) -> PathBuf {
        self.win_root.join("logs").join("llama_server.log")
    }
    pub fn cpu_log(&self) -> PathBuf {
        self.win_root.join("logs").join("cpu_server.log")
    }
    pub fn npu_log(&self) -> PathBuf {
        self.win_root.join("logs").join("geniex_server.log")
    }
    pub fn stt_root(&self) -> PathBuf {
        self.win_root
            .parent()
            .unwrap_or(&self.win_root)
            .join("whisper-server")
    }
    pub fn stt_log(&self) -> PathBuf {
        self.stt_root().join("logs").join("whisper_server.log")
    }
    pub fn npu_stt_log(&self) -> PathBuf {
        self.stt_root().join("logs").join("npu_stt.log")
    }
    pub fn npu_stt_dir(&self) -> PathBuf {
        self.stt_root().join("npu")
    }
    pub fn stt_scripts(&self) -> PathBuf {
        self.stt_root().join("scripts")
    }
    pub fn geniex_path(&self) -> PathBuf {
        self.win_root
            .parent()
            .unwrap_or(&self.win_root)
            .join("AppData")
            .join("Local")
            .join("GenieX CLI")
            .join("geniex.exe")
    }
    pub fn quantizer_path(&self) -> PathBuf {
        self.win_root
            .join("llama.cpp")
            .join("build-opencl")
            .join("bin")
            .join("llama-quantize.exe")
    }
    pub fn cpu_bin_path(&self) -> PathBuf {
        self.win_root
            .parent()
            .unwrap_or(&self.win_root)
            .join(".unsloth")
            .join("llama.cpp")
            .join("build")
            .join("bin")
            .join("Release")
            .join("llama-server.exe")
    }
    pub fn open_code_config(&self) -> PathBuf {
        if let Ok(v) = std::env::var("OPENCODE_CONFIG")
            && !v.is_empty()
        {
            return PathBuf::from(v);
        }
        let home = std::env::var("HOME").unwrap_or_else(|_| "/root".into());
        PathBuf::from(home)
            .join(".config")
            .join("opencode")
            .join("opencode.jsonc")
    }
    pub fn win_script(&self, name: &str) -> PathBuf {
        let nested = self.win_root.join("scripts").join("windows").join(name);
        if nested.exists() {
            return nested;
        }
        let flat = self.win_root.join("scripts").join(name);
        if flat.exists() {
            return flat;
        }
        nested
    }
    pub fn to_win(&self, path: &Path) -> String {
        path.to_string_lossy()
            .replace("/mnt/c/", "C:\\")
            .replace('/', "\\")
    }
    pub fn cmd_exe(&self) -> &'static str {
        "/mnt/c/Windows/System32/cmd.exe"
    }
    pub fn powershell_exe(&self) -> &'static str {
        "/mnt/c/Windows/System32/WindowsPowerShell/v1.0/powershell.exe"
    }
}
