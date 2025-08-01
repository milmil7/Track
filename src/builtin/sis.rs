use sysinfo::{System, SystemExt, CpuExt, DiskExt, NetworkExt, ProcessExt};
use chrono::{Local, Duration};
use std::{env, process::Command};
use get_if_addrs::get_if_addrs;
use colored::*;

pub fn sis_command(args: Vec<String>) {
    let mut sys = System::new_all();
    sys.refresh_all();

    if args.contains(&"--general".to_string()) {
        let hostname = sys.host_name().unwrap_or_else(|| "Unknown".to_string());
        let os_name = sys.name().unwrap_or_else(|| "Unknown".to_string());
        let os_version = sys.os_version().unwrap_or_else(|| "Unknown".to_string());
        let kernel_version = sys.kernel_version().unwrap_or_else(|| "Unknown".to_string());
        let uptime_secs = sys.uptime();
        let days = uptime_secs / 86400;
        let hours = (uptime_secs % 86400) / 3600;
        let minutes = (uptime_secs % 3600) / 60;
        let arch = env::consts::ARCH;
        let now = Local::now();
        let boot_time = now - Duration::seconds(uptime_secs as i64);

        println!("\n{}", "🔎 General System Information".bold().bright_cyan());
        println!("{}", "──────────────────────────────".bright_cyan());
        println!("{:<15} {}", "Hostname:".yellow(), hostname.green());
        println!("{:<15} {} {}", "OS:".yellow(), os_name.green(), os_version.green());
        println!("{:<15} {}", "Kernel:".yellow(), kernel_version.green());
        println!("{:<15} {}", "Architecture:".yellow(), arch.green());
        println!("{:<15} {} days, {} hours, {} minutes",
                 "Uptime:".yellow(), days.to_string().green(), hours.to_string().green(), minutes.to_string().green());
        println!("{:<15} {}", "Boot Time:".yellow(), boot_time.format("%Y-%m-%d %H:%M:%S").to_string().green());
    }

    if args.contains(&"--cpu".to_string()) {
        let cpus = sys.cpus();
        let cpu_brand = if !cpus.is_empty() { cpus[0].brand().to_string() } else { "Unknown".to_string() };
        let cpu_freq = if !cpus.is_empty() { cpus[0].frequency() } else { 0 };
        let logical_cores = cpus.len();
        let physical_cores = sys.physical_core_count().unwrap_or(0);

        println!("\n{}", "🧠 CPU Information".bold().bright_magenta());
        println!("{}", "────────────────────".bright_magenta());
        println!("{:<20} {}", "CPU Model:".yellow(), cpu_brand.green());
        println!("{:<20} {}", "Physical Cores:".yellow(), physical_cores.to_string().green());
        println!("{:<20} {}", "Logical Threads:".yellow(), logical_cores.to_string().green());
        println!("{:<20} {} MHz", "Frequency:".yellow(), cpu_freq.to_string().green());

        println!("\n{}", "Per-Core Usage:".blue().bold());
        for (i, cpu) in cpus.iter().enumerate() {
            println!("  {:<3} → {:>5.2}% CPU", format!("Core {}", i).yellow(), cpu.cpu_usage());
        }

        let load = sys.load_average();
        println!("\n{}", "Load Average:".blue().bold());
        println!("  1 min : {:.2} | 5 min : {:.2} | 15 min : {:.2}",
                 load.one, load.five, load.fifteen);
    }

    if args.contains(&"--mem".to_string()) {
        let total_ram = sys.total_memory();
        let used_ram = sys.used_memory();
        let free_ram = total_ram.saturating_sub(used_ram);
        let total_swap = sys.total_swap();
        let used_swap = sys.used_swap();

        println!("\n{}", "💾 Memory Information".bold().bright_blue());
        println!("{}", "──────────────────────".bright_blue());
        println!("{:<15} {:.2} GB", "Total RAM:".yellow(), total_ram as f64 / 1_048_576.0);
        println!("{:<15} {:.2} GB", "Used RAM:".yellow(), used_ram as f64 / 1_048_576.0);
        println!("{:<15} {:.2} GB", "Free RAM:".yellow(), free_ram as f64 / 1_048_576.0);
        println!("{:<15} {:.2} GB", "Total Swap:".yellow(), total_swap as f64 / 1_048_576.0);
        println!("{:<15} {:.2} GB", "Used Swap:".yellow(), used_swap as f64 / 1_048_576.0);
    }

    if args.contains(&"--disk".to_string()) {
        println!("\n{}", "🗄️ Disk Information".bold().bright_yellow());
        println!("{}", "─────────────────────".bright_yellow());

        for disk in sys.disks() {
            let name = disk.name().to_string_lossy();
            let mount_point = disk.mount_point().to_string_lossy();
            let fs_type = String::from_utf8_lossy(disk.file_system()).to_string();
            let total_space = disk.total_space();
            let available_space = disk.available_space();
            let used_space = total_space.saturating_sub(available_space);

            println!("{:<15} {}", "Device:".yellow(), name.green());
            println!("{:<15} {}", "Mount:".yellow(), mount_point.green());
            println!("{:<15} {}", "FS Type:".yellow(), fs_type.green());
            println!("{:<15} {:.2} GB", "Total:".yellow(), total_space as f64 / 1_073_741_824.0);
            println!("{:<15} {:.2} GB", "Used:".yellow(), used_space as f64 / 1_073_741_824.0);
            println!("{:<15} {:.2} GB", "Free:".yellow(), available_space as f64 / 1_073_741_824.0);
            println!("{}", "──────────────────────────────".bright_black());
        }
    }

    if args.contains(&"--net".to_string()) {
        println!("\n{}", "🌐 Network Interfaces".bold().bright_green());
        println!("{}", "──────────────────────".bright_green());

        for (name, data) in sys.networks() {
            println!("{:<15} {}", "Interface:".yellow(), name.green());
            println!("  {:<13} {:.2} MB", "Received:".yellow(), data.received() as f64 / 1_048_576.0);
            println!("  {:<13} {:.2} MB", "Transmitted:".yellow(), data.transmitted() as f64 / 1_048_576.0);
            println!("{}", "──────────────────────────────".bright_black());
        }

        if let Ok(ifaces) = get_if_addrs() {
            println!("\n{}", "Detailed IP Info:".blue().bold());
            for iface in ifaces {
                println!("{:<15} {}", "Interface:".yellow(), iface.name.green());
                println!("  {:<13} {}", "IP:".yellow(), iface.addr.ip().to_string().green());
            }
        }
    }

    if args.contains(&"--proc".to_string()) {
        println!("\n{}", "⚡ Processes".bold().bright_red());
        println!("{}", "─────────────".bright_red());

        let processes = sys.processes();
        println!("{:<15} {}", "Total:".yellow(), processes.len().to_string().green());

        let mut by_cpu: Vec<_> = processes.values().collect();
        by_cpu.sort_by(|a, b| b.cpu_usage().partial_cmp(&a.cpu_usage()).unwrap());

        println!("\n{}", "Top 5 by CPU:".blue().bold());
        for proc in by_cpu.iter().take(5) {
            println!("{} [{}] - {:.2}% CPU - {:.2} MB RAM",
                     proc.name().green(),
                     proc.pid().to_string().cyan(),
                     proc.cpu_usage(),
                     proc.memory() as f64 / 1024.0
            );
        }

        let mut by_mem: Vec<_> = processes.values().collect();
        by_mem.sort_by_key(|p| -(p.memory() as i64));

        println!("\n{}", "Top 5 by Memory:".blue().bold());
        for proc in by_mem.iter().take(5) {
            println!("{} [{}] - {:.2} MB RAM - {:.2}% CPU",
                     proc.name().green(),
                     proc.pid().to_string().cyan(),
                     proc.memory() as f64 / 1024.0,
                     proc.cpu_usage()
            );
        }
    }

    if args.contains(&"--gpu".to_string()) {
        println!("\n{}", "🎮 GPU Information".bold().bright_magenta());
        println!("{}", "────────────────────".bright_magenta());

        #[cfg(target_os = "windows")]
        {
            let output = Command::new("wmic")
                .args(["path", "win32_VideoController", "get", "name,AdapterRAM"])
                .output();
            match output {
                Ok(o) => println!("{}", String::from_utf8_lossy(&o.stdout).green()),
                Err(e) => println!("Failed: {}", e),
            }
        }

        #[cfg(target_os = "linux")]
        {
            let output = Command::new("sh")
                .arg("-c")
                .arg("lshw -C display || nvidia-smi")
                .output();
            match output {
                Ok(o) => println!("{}", String::from_utf8_lossy(&o.stdout).green()),
                Err(e) => println!("Failed: {}", e),
            }
        }

        #[cfg(target_os = "macos")]
        {
            let output = Command::new("system_profiler")
                .arg("SPDisplaysDataType")
                .output();
            match output {
                Ok(o) => println!("{}", String::from_utf8_lossy(&o.stdout).green()),
                Err(e) => println!("Failed: {}", e),
            }
        }
    }
}
