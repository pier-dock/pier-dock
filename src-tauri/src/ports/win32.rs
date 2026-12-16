fn parse(output: &str) -> Vec<(u16, u32)> {
    output
        .lines()
        .filter_map(|line| {
            let fields: Vec<&str> = line.split_whitespace().collect();
            let [protocol, local, remote, _, pid] = fields[..] else { return None };
            if protocol != "TCP" || !matches!(remote, "0.0.0.0:0" | "[::]:0") {
                return None;
            }
            Some((local.rsplit_once(':')?.1.parse().ok()?, pid.parse().ok()?))
        })
        .collect()
}

#[cfg(windows)]
pub fn scan() -> Result<Vec<super::LocalPort>, String> {
    use std::os::windows::process::CommandExt;
    use sysinfo::{Pid, ProcessesToUpdate, System};

    let output = std::process::Command::new("netstat").arg("-ano").creation_flags(0x0800_0000).output().map_err(|e| e.to_string())?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
    }
    let listening = parse(&String::from_utf8_lossy(&output.stdout));
    let pids: Vec<Pid> = listening.iter().map(|(_, pid)| Pid::from_u32(*pid)).collect();
    let mut sys = System::new();
    sys.refresh_processes(ProcessesToUpdate::Some(&pids), true);
    Ok(listening
        .into_iter()
        .map(|(port, pid)| {
            let name = sys.process(Pid::from_u32(pid)).map(|p| crate::usage::app_name(&p.name().to_string_lossy(), p.exe())).unwrap_or_default();
            super::LocalPort { port, pid: (pid > 4).then_some(pid), name }
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::parse;

    #[test]
    fn reads_listeners_whatever_the_language_of_the_state_column() {
        let output = "\r\nConexões ativas\r\n\r\n  Proto  Endereço local  Endereço externo  Estado  PID\r\n  TCP    0.0.0.0:3000      0.0.0.0:0         ESCUTANDO       812\r\n  TCP    [::]:5173         [::]:0            LISTENING       990\r\n  TCP    127.0.0.1:50000   127.0.0.1:3000    ESTABELECIDA    444\r\n  UDP    0.0.0.0:5353      *:*                               120\r\n";
        assert_eq!(parse(output), vec![(3000, 812), (5173, 990)]);
    }
}
