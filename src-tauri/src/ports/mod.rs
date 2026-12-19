#[cfg(target_os = "linux")]
mod linux;
#[cfg(any(target_os = "macos", test))]
mod macos;
#[cfg(any(windows, test))]
mod win32;

#[cfg(target_os = "linux")]
use linux::scan;
#[cfg(target_os = "macos")]
use macos::scan;
#[cfg(windows)]
use win32::scan;

use std::time::{Duration, Instant};

use serde::Serialize;
use sysinfo::{Pid, ProcessesToUpdate, Signal, System};
use tauri::AppHandle;
use tauri_plugin_opener::OpenerExt;

use crate::util::ErrStr;

const MIN_PORT: u16 = 1024;
const STOP_WAIT: Duration = Duration::from_secs(3);

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LocalPort {
    pub port: u16,
    pub pid: Option<u32>,
    pub name: String,
}

fn visible(mut ports: Vec<LocalPort>, own: u32) -> Vec<LocalPort> {
    ports.retain(|p| p.port >= MIN_PORT && p.pid != Some(own));
    ports.sort_by_key(|p| (p.port, p.pid.is_none(), p.pid));
    ports.dedup_by(|next, kept| next.port == kept.port && (next.pid == kept.pid || next.pid.is_none()));
    ports
}

#[tauri::command]
pub async fn local_ports() -> Result<Vec<LocalPort>, String> {
    tauri::async_runtime::spawn_blocking(|| scan().map(|ports| visible(ports, std::process::id()))).await.err_str()?
}

#[tauri::command]
pub fn open_local_port(app: AppHandle, port: u16) -> Result<(), String> {
    app.opener().open_url(format!("http://localhost:{port}"), None::<&str>).err_str()
}

fn owns(port: u16, pid: u32) -> Result<bool, String> {
    Ok(scan()?.iter().any(|p| p.port == port && p.pid == Some(pid)))
}

fn stop(port: u16, pid: u32, force: bool) -> Result<bool, String> {
    if pid == std::process::id() {
        return Err(crate::i18n::tr("o Pier não pode encerrar a si mesmo", "Pier can't quit itself", "Pier kendini sonlandıramaz").to_string());
    }
    if !owns(port, pid)? {
        return Ok(true);
    }
    let target = Pid::from_u32(pid);
    let mut sys = System::new();
    sys.refresh_processes(ProcessesToUpdate::Some(&[target]), true);
    let Some(process) = sys.process(target) else { return Ok(true) };
    let sent = if force { process.kill() } else { process.kill_with(Signal::Term).unwrap_or_else(|| process.kill()) };
    if !sent {
        return Err(crate::i18n::tr("o sistema não deixou encerrar esse processo", "the system didn't allow stopping that process", "sistem bu işlemin sonlandırılmasına izin vermedi").to_string());
    }
    let started = Instant::now();
    while started.elapsed() < STOP_WAIT {
        std::thread::sleep(Duration::from_millis(150));
        if !owns(port, pid)? {
            return Ok(true);
        }
    }
    Ok(false)
}

#[tauri::command]
pub async fn stop_local_port(port: u16, pid: u32, force: bool) -> Result<bool, String> {
    tauri::async_runtime::spawn_blocking(move || stop(port, pid, force)).await.err_str()?
}

#[cfg(test)]
mod tests {
    use super::*;

    fn port(port: u16, pid: Option<u32>) -> LocalPort {
        LocalPort { port, pid, name: String::new() }
    }

    #[test]
    fn hides_system_ports_and_pier_itself() {
        let ports = visible(vec![port(22, Some(1)), port(3000, Some(7)), port(4000, Some(99))], 99);
        assert_eq!(ports, vec![port(3000, Some(7))]);
    }

    #[test]
    fn merges_ipv4_and_ipv6_and_prefers_a_known_owner() {
        let ports = visible(vec![port(5173, None), port(5173, Some(7)), port(5173, Some(7)), port(3000, None), port(3000, None)], 99);
        assert_eq!(ports, vec![port(3000, None), port(5173, Some(7))]);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn stops_the_process_that_owns_a_port() {
        let free = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let mut child = std::process::Command::new("python3")
            .args(["-I", "-m", "http.server", "--bind", "127.0.0.1", &free.to_string()])
            .current_dir(std::env::temp_dir())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let pid = child.id();
        let listening = (0..50).any(|_| {
            std::thread::sleep(Duration::from_millis(100));
            owns(free, pid).unwrap()
        });
        let reaper = std::thread::spawn(move || child.wait());
        if !listening {
            let _ = std::process::Command::new("kill").arg(pid.to_string()).status();
        }
        assert!(listening);
        assert!(stop(free, pid, false).unwrap());
        reaper.join().unwrap().unwrap();
        assert!(!owns(free, pid).unwrap());
    }
}
