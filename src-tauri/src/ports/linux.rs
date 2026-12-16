use std::collections::HashMap;
use std::fs;
use std::path::Path;

use super::LocalPort;

fn parse(table: &str) -> Vec<(u16, u64)> {
    table
        .lines()
        .skip(1)
        .filter_map(|line| {
            let fields: Vec<&str> = line.split_whitespace().collect();
            if fields.get(3) != Some(&"0A") {
                return None;
            }
            let port = u16::from_str_radix(fields.get(1)?.rsplit_once(':')?.1, 16).ok()?;
            Some((port, fields.get(9)?.parse().ok()?))
        })
        .collect()
}

fn owners(inodes: &[(u16, u64)]) -> HashMap<u64, u32> {
    let mut found = HashMap::new();
    let Ok(processes) = fs::read_dir("/proc") else { return found };
    for process in processes.flatten() {
        let Some(pid) = process.file_name().to_str().and_then(|n| n.parse::<u32>().ok()) else { continue };
        let Ok(descriptors) = fs::read_dir(process.path().join("fd")) else { continue };
        for descriptor in descriptors.flatten() {
            let Ok(link) = fs::read_link(descriptor.path()) else { continue };
            let Some(inode) = link.to_str().and_then(|l| l.strip_prefix("socket:[")?.strip_suffix(']')?.parse::<u64>().ok()) else { continue };
            if inodes.iter().any(|(_, i)| *i == inode) {
                found.entry(inode).and_modify(|owner: &mut u32| *owner = (*owner).min(pid)).or_insert(pid);
            }
        }
    }
    found
}

fn name(pid: u32) -> String {
    let dir = Path::new("/proc").join(pid.to_string());
    let exe = fs::read_link(dir.join("exe")).ok().and_then(|p| Some(p.file_name()?.to_string_lossy().trim_end_matches(" (deleted)").to_string()));
    exe.or_else(|| Some(fs::read_to_string(dir.join("comm")).ok()?.trim().to_string())).unwrap_or_default()
}

pub fn scan() -> Result<Vec<LocalPort>, String> {
    let mut listening = parse(&fs::read_to_string("/proc/net/tcp").map_err(|e| e.to_string())?);
    if let Ok(table) = fs::read_to_string("/proc/net/tcp6") {
        listening.extend(parse(&table));
    }
    let owners = owners(&listening);
    Ok(listening
        .into_iter()
        .map(|(port, inode)| {
            let pid = owners.get(&inode).copied();
            LocalPort { port, pid, name: pid.map(name).unwrap_or_default() }
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::parse;

    #[test]
    fn reads_only_listening_sockets() {
        let table = "  sl  local_address rem_address   st tx_queue rx_queue tr tm->when retrnsmt   uid        timeout inode
   0: 0100007F:1435 00000000:0000 0A 00000000:00000000 00:00000000 00000000  1000        0 424242 1 0000000000000000 100 0 0 10 0
   1: 0100007F:9C40 0100007F:1435 01 00000000:00000000 00:00000000 00000000  1000        0 424243 1 0000000000000000 20 4 30 10 -1";
        assert_eq!(parse(table), vec![(5173, 424242)]);
    }

    #[test]
    fn reads_ipv6_addresses() {
        let table = "header
   0: 00000000000000000000000000000000:0BB8 00000000000000000000000000000000:0000 0A 00000000:00000000 00:00000000 00000000  1000        0 99 1 0 100 0 0 10 0";
        assert_eq!(parse(table), vec![(3000, 99)]);
    }
}
