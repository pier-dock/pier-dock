use super::LocalPort;

fn parse(output: &str) -> Vec<LocalPort> {
    let mut ports = Vec::new();
    let mut pid = None;
    let mut name = String::new();
    for line in output.lines() {
        if let Some(value) = line.strip_prefix('p') {
            pid = value.parse().ok();
            name.clear();
        } else if let Some(value) = line.strip_prefix('c') {
            name = value.to_string();
        } else if let Some(port) = line.strip_prefix('n').and_then(|a| a.rsplit_once(':')?.1.parse().ok()) {
            ports.push(LocalPort { port, pid, name: name.clone() });
        }
    }
    ports
}

#[cfg(target_os = "macos")]
pub fn scan() -> Result<Vec<LocalPort>, String> {
    let output = std::process::Command::new("/usr/sbin/lsof")
        .args(["+c", "0", "-nP", "-iTCP", "-sTCP:LISTEN", "-Fpcn"])
        .output()
        .map_err(|e| e.to_string())?;
    if !output.status.success() && !output.stderr.is_empty() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
    }
    Ok(parse(&String::from_utf8_lossy(&output.stdout)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_every_port_of_each_process() {
        let output = "p812\ncnode\nf23\nn*:3000\nf24\nn[::1]:5173\np990\ncpostgres\nf7\nn127.0.0.1:5432\n";
        let port = |port, pid, name: &str| LocalPort { port, pid: Some(pid), name: name.into() };
        assert_eq!(parse(output), vec![port(3000, 812, "node"), port(5173, 812, "node"), port(5432, 990, "postgres")]);
    }
}
