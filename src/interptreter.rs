use std::borrow::Borrow;
use std::cmp::{Ordering, PartialEq};
use std::collections::HashMap;
use crate::{builtin, load_command_files, GLOBAL_ENV};
use crate::builtin::cd::cd_command;
use crate::builtin::don::don;
use crate::builtin::ls::ls_command;
use crate::builtin::ping::ping_command;
use crate::environment::Environment;
use crate::lexer::{Lexer, Token};
use crate::parser::{
    lex, parser, ArgDef, BinOp, ExportSpec, Expr, ImportSpec, PatternParser, Redirect, RedirectKind, Stmt, UnOp, BUILTIN_FUNCTIONS_
};
use ariadne::ColorGenerator;
use chumsky::Parser;
use chumsky::chain::Chain;
use colored::Colorize;
use std::ops::Range;
#[cfg(target_os = "windows")]
use std::os::windows::process::ExitStatusExt;
use std::pin::Pin;
use std::process::{Command, ExitStatus};
use std::sync::{Arc, Mutex};
use std::{fmt, io};


use logos::Span as Spany;
#[cfg(target_os = "windows")]
use windows_sys::Win32::UI::WindowsAndMessaging::{
    HWND_BROADCAST, SMTO_ABORTIFHUNG, SendMessageTimeoutA, WM_SETTINGCHANGE,
};



use crate::builtin::iconf::ifconfig_command;


use crate::builtin::sis::sis_command;
#[cfg(target_os = "linux")]
use std::env;
use std::env::current_exe;
#[cfg(target_os = "linux")]
use std::fs::OpenOptions;
use std::io::Write;
#[cfg(target_os = "linux")]
use std::os::unix::process::ExitStatusExt;
#[cfg(target_os = "windows")]
use winreg::RegKey;
#[cfg(target_os = "windows")]
use winreg::enums::*;

pub fn unset_env_var_permanent(key: &str) -> io::Result<()> {
    #[cfg(target_os = "windows")]
    {
        unset_env_var_windows(key)?;
    }

    #[cfg(any(target_os = "linux", target_os = "macos"))]
    {
        unset_env_var_unix(key)?;
    }

    Ok(())
}

#[cfg(target_os = "windows")]
fn unset_env_var_windows(key: &str) -> io::Result<()> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let env = hkcu.open_subkey_with_flags("Environment", KEY_WRITE | KEY_READ)?;

    if env.delete_value(key).is_ok() {
        
        unsafe {
            SendMessageTimeoutA(
                HWND_BROADCAST,
                WM_SETTINGCHANGE,
                0,
                "Environment\0".as_ptr() as isize,
                SMTO_ABORTIFHUNG,
                5000,
                std::ptr::null_mut(),
            );
        }
        println!(
            "✅ Removed permanent environment variable on Windows: {}",
            key
        );
    } else {
        println!("ℹ️ Variable '{}' was not set in Windows registry.", key);
    }
    Ok(())
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn unset_env_var_unix(key: &str) -> io::Result<()> {
    let home_dir = dirs::home_dir()
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "Home dir not found"))?;
    let mut shell_rc = home_dir.join(".bashrc");

    if env::var("SHELL").unwrap_or_default().contains("zsh") {
        shell_rc = home_dir.join(".zshrc");
    }

    if shell_rc.exists() {
        use std::fs::read_to_string;
        use std::fs::write;
        let contents = read_to_string(&shell_rc)?;
        let new_contents = contents
            .lines()
            .filter(|line| !line.trim_start().starts_with(&format!("export {}=", key)))
            .collect::<Vec<_>>()
            .join("\n");
        write(&shell_rc, new_contents)?;
        println!(
            "✅ Removed lines setting '{}' from {}",
            key,
            shell_rc.display()
        );
    } else {
        println!("ℹ️ {} not found, nothing to unset.", shell_rc.display());
    }

    Ok(())
}
pub fn set_env_var_permanent(key: &str, value: &str) -> io::Result<()> {
    #[cfg(target_os = "windows")]
    {
        set_env_var_windows(key, value)?;
    }

    #[cfg(any(target_os = "linux", target_os = "macos"))]
    {
        set_env_var_unix(key, value)?;
    }

    Ok(())
}

#[cfg(target_os = "windows")]
fn set_env_var_windows(key: &str, value: &str) -> io::Result<()> {
    
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let (env, _) = hkcu.create_subkey("Environment")?;
    env.set_value(key, &value)?;

    
    unsafe {
        SendMessageTimeoutA(
            HWND_BROADCAST,
            WM_SETTINGCHANGE,
            0,
            "Environment\0".as_ptr() as isize,
            SMTO_ABORTIFHUNG,
            5000,
            std::ptr::null_mut(),
        );
    }

    println!(
        "✅ Set permanent environment variable on Windows: {} = {}",
        key, value
    );
    Ok(())
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn set_env_var_unix(key: &str, value: &str) -> io::Result<()> {
    let home_dir = dirs::home_dir()
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "Home dir not found"))?;

    
    let mut shell_rc = home_dir.join(".bashrc");
    if env::var("SHELL").unwrap_or_default().contains("zsh") {
        shell_rc = home_dir.join(".zshrc");
    }

    
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&shell_rc)?;

    writeln!(file, "export {}=\"{}\"", key, value)?;

    println!(
        "✅ Appended to {}: export {}=\"{}\"",
        shell_rc.display(),
        key,
        value
    );
    Ok(())
}
static BUILTIN_FUNCTIONS: &[(&str, fn(Vec<Value>) -> Result<Value, RuntimeError>)] = &[
    ("len", |args| {
        if let Some(Value::Array(arr)) = args.get(0) {
            let len = arr.lock().unwrap().len();
            Ok(Value::Number(len as f64))
        } else {
            Err(RuntimeError::InvalidArgument(
                "len expects an array".to_string(),
                0..0,
            ))
        }
    }),
    ("sqrt", |args| {
        if let Some(Value::Number(num)) = args.get(0) {
            Ok(Value::Number(num.sqrt()))
        } else {
            Err(RuntimeError::InvalidArgument(
                "sqrt expects a number".to_string(),
                0..0,
            ))
        }
    }),
];

static BUILTIN_COMMANDS: &[(&str, fn(Vec<String>) -> Result<Value, RuntimeError>)] = &[
    ("echo", |args| {
        let output = args.join(" ");
        println!("{}", output);
        Ok(Value::Null)
    }),
    ("exit", |args| {
        let code = args.get(0).and_then(|x| x.parse::<i32>().ok()).unwrap_or(0);
        std::process::exit(code);
    }),
    ("cd", |args| {
        cd_command(args);
        Ok(Value::Null)
    }),
    ("pwd", |_| {
        let current_dir = std::env::current_dir().map_err(|e| RuntimeError::IOError(e, 0..0))?;
        println!("{}", current_dir.display());
        Ok(Value::Null)
    }),
    ("ls", |args| {
        let res = ls_command(args).map_err(|e| e.to_string());
        match res {
            Ok(_) => {}
            Err(e) => println!("{}", e)
        };
        Ok(Value::Null)
    }),
    ("icof", |args| {
        ifconfig_command(args).unwrap();
        Ok(Value::Null)
    }),
    ("ping", |args: Vec<String>| {
        ping_command(args);
        Ok(Value::Null)
    }),
    ("netstat", |args: Vec<String>| {
        builtin::netstat::netstat_command(args);
        Ok(Value::Null)
    }),
    ("don", |args: Vec<String>| {
        match don(args) {
            Ok(_) => println!("{}", Colorize::green("Don Succeeded")), 
            Err(e) => {
                println!("{} {}", Colorize::red("Don failed: {:?}"), e.string());
            }
        };
        Ok(Value::Null)
    }),
    ("mkdir", |args| {
        if let Some(path) = args.get(0) {
            std::fs::create_dir(path).map_err(|e| RuntimeError::IOError(e, 0..0))?;
            Ok(Value::Null)
        } else {
            Err(RuntimeError::InvalidArgument(
                "Missing argument for mkdir".to_string(),
                0..0,
            ))
        }
    }),
    ("rmdir", |args| {
        if let Some(path) = args.get(0) {
            std::fs::remove_dir(path).map_err(|e| RuntimeError::IOError(e, 0..0))?;
            Ok(Value::Null)
        } else {
            Err(RuntimeError::InvalidArgument(
                "Missing argument for rmdir".to_string(),
                0..0,
            ))
        }
    }),
    ("grim", |args| builtin::grim::grim_command(args)),
    ("resrc", |_args:Vec<String>| { 
        match load_command_files() {
            Ok(files) => {
                for (i, content) in files.iter().enumerate() {
                    sandboxed_eval(content, Some(GLOBAL_ENV.clone()));
                }
            }
            Err(e) => eprintln!("Failed to load commands: {}", e),
        };
        Ok(Value::Null)
     }),
    ("download", |args: Vec<String>| {
        use crossterm::{
            event::{Event, KeyCode, KeyModifiers, poll, read},
            execute,
            terminal::{
                EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
            },
        };
        use ratatui::{
            Terminal,
            backend::CrosstermBackend,
            layout::{Constraint, Direction, Layout},
            style::{Color, Style},
            text::{Line, Span},
            widgets::{Block, Borders, Gauge, Paragraph},
        };
        use reqwest::blocking::Client;
        use std::{
            fs::File,
            io::{Read, Write},
            sync::mpsc,
            thread,
            time::{Duration, Instant},
        };

        const MAX_CONCURRENT: usize = 5;

        if args.len() < 2 || args.len() % 2 != 0 {
            println!("Usage: download <url> <output_file> [<url> <output_file> ...]");
            return Ok(Value::Null);
        }

        let mut jobs = Vec::new();
        let mut i = 0;
        while i + 1 < args.len() {
            let mut url = args[i].clone();
            url.pop();
            url.remove(0);
            let mut file = args[i + 1].clone();
            file.pop();
            file.remove(0);
            jobs.push((url, file));
            i += 2;
        }

        
        let (tx, rx) = mpsc::channel();
        
        let (sem_tx, sem_rx) = mpsc::sync_channel(MAX_CONCURRENT);

        
        for _ in 0..MAX_CONCURRENT {
            sem_tx.send(()).unwrap();
        }
        let sem_rx = Arc::new(Mutex::new(sem_rx)); 

        for (idx, (url, file)) in jobs.iter().enumerate() {
            let sem_rx = Arc::clone(&sem_rx);
            let url = url.clone();
            let file = file.clone();
            let tx = tx.clone();
            let sem_tx = sem_tx.clone();

            thread::spawn(move || {
                

                let _ = sem_rx.lock().unwrap().recv().unwrap();

                let mut downloaded = 0u64;

                let mut file_out = if let Ok(meta) = std::fs::metadata(&file) {
                    downloaded = meta.len();
                    match File::options().append(true).open(&file) {
                        Ok(f) => f,
                        Err(e) => {
                            tx.send(Err((idx, format!("Resume open failed: {}", e))))
                                .ok();
                            sem_tx.send(()).unwrap();
                            return;
                        }
                    }
                } else {
                    match File::create(&file) {
                        Ok(f) => f,
                        Err(e) => {
                            tx.send(Err((idx, format!("File create failed: {}", e))))
                                .ok();
                            sem_tx.send(()).unwrap();
                            return;
                        }
                    }
                };

                let client = Client::new();
                let mut req = client.get(&url);
                if downloaded > 0 {
                    req = req.header("Range", format!("bytes={}-", downloaded));
                }

                let mut res = match req.send() {
                    Ok(r) => r,
                    Err(e) => {
                        tx.send(Err((idx, format!("Request failed: {}", e)))).ok();
                        sem_tx.send(()).unwrap();
                        return;
                    }
                };

                let total_size = if let Some(cl) = res.content_length() {
                    downloaded + cl
                } else {
                    0
                };

                let mut buffer = [0; 8192];
                let mut last_check = Instant::now();
                let mut last_downloaded = downloaded;
                let mut speed = 0.0;
                let mut eta_str = "Calculating...".to_string();

                loop {
                    let n = match res.read(&mut buffer) {
                        Ok(0) => break,
                        Ok(n) => n,
                        Err(e) => {
                            tx.send(Err((idx, format!("Network read failed: {}", e))))
                                .ok();
                            sem_tx.send(()).unwrap();
                            return;
                        }
                    };
                    if let Err(e) = file_out.write_all(&buffer[..n]) {
                        tx.send(Err((idx, format!("Write failed: {}", e)))).ok();
                        sem_tx.send(()).unwrap();
                        return;
                    }
                    downloaded += n as u64;

                    if last_check.elapsed() >= Duration::from_millis(500) {
                        let elapsed_secs = last_check.elapsed().as_secs_f64();
                        let delta = downloaded - last_downloaded;
                        speed = delta as f64 / elapsed_secs;
                        if speed > 0.0 && total_size > 0 {
                            let remaining = (total_size - downloaded) as f64;
                            let eta_secs = remaining / speed;
                            eta_str = format!("{:.1}s remaining", eta_secs);
                        }
                        last_check = Instant::now();
                        last_downloaded = downloaded;
                    }

                    tx.send(Ok((idx, downloaded, total_size, speed, eta_str.clone())))
                        .ok();
                    thread::sleep(Duration::from_millis(10));
                }

                tx.send(Ok((idx, downloaded, total_size, speed, "Done".into())))
                    .ok();
                sem_tx.send(()).unwrap(); 
            });
        }

        enable_raw_mode().unwrap();
        let mut stdout = std::io::stdout();
        execute!(stdout, EnterAlternateScreen).unwrap();
        let backend = CrosstermBackend::new(stdout);
        let mut terminal = Terminal::new(backend).unwrap();

        let mut states = vec![(0u64, 0u64, 0.0, String::from("...")); jobs.len()];
        let mut errors = vec![None; jobs.len()];
        let mut cancel = false;

        while !cancel {
            if poll(Duration::from_millis(10)).unwrap() {
                if let Event::Key(key) = read().unwrap() {
                    if key.code == KeyCode::Char('q')
                        || (key.code == KeyCode::Char('c')
                            && key.modifiers.contains(KeyModifiers::CONTROL))
                    {
                        cancel = true;
                        break;
                    }
                }
            }

            while let Ok(msg) = rx.try_recv() {
                match msg {
                    Ok((idx, downloaded, total, speed, eta)) => {
                        states[idx] = (downloaded, total, speed, eta);
                    }
                    Err((idx, err_msg)) => {
                        errors[idx] = Some(err_msg);
                    }
                }
            }

            terminal
                .draw(|f| {
                    let size = f.area();
                    let constraints = vec![Constraint::Length(3); jobs.len() * 2];
                    let chunks = Layout::default()
                        .direction(Direction::Vertical)
                        .margin(1)
                        .constraints(constraints)
                        .split(size);

                    for (i, (downloaded, total, speed, eta)) in states.iter().enumerate() {
                        let percent = if *total > 0 {
                            *downloaded as f64 / *total as f64
                        } else {
                            0.0
                        };

                        let mut title =
                            format!("{} ({}/{}) KB", jobs[i].1, downloaded / 1024, total / 1024);
                        let mut color = Color::Green;

                        if let Some(_err) = &errors[i] {
                            title = format!("{} [ERROR]", jobs[i].1);
                            color = Color::Red;
                        }

                        let gauge = Gauge::default()
                            .block(Block::default().borders(Borders::ALL).title(title))
                            .gauge_style(Style::default().fg(color))
                            .ratio(percent);
                        f.render_widget(gauge, chunks[i * 2]);

                        let info_text = if let Some(err) = &errors[i] {
                            vec![Line::from(Span::styled(
                                err.clone(),
                                Style::default().fg(Color::Red),
                            ))]
                        } else {
                            vec![Line::from(Span::raw(format!(
                                "Speed: {:.1} KB/s | {}",
                                speed / 1024.0,
                                eta
                            )))]
                        };
                        let stats = Paragraph::new(info_text).block(Block::default());
                        f.render_widget(stats, chunks[i * 2 + 1]);
                    }
                })
                .unwrap();

            if states
                .iter()
                .enumerate()
                .all(|(i, (d, t, _, _))| (*d >= *t && *t > 0) || errors[i].is_some())
            {
                break;
            }

            thread::sleep(Duration::from_millis(50));
        }

        disable_raw_mode().unwrap();
        execute!(terminal.backend_mut(), LeaveAlternateScreen).unwrap();

        if cancel {
            println!("Download cancelled.");
        } else if errors.iter().any(|e| e.is_some()) {
            println!("Some downloads failed:");
            for (i, err) in errors.iter().enumerate() {
                if let Some(e) = err {
                    println!(" - {}: {}", jobs[i].1, e);
                }
            }
        } else {
            println!("All downloads complete!");
        }

        Ok(Value::Null)
    }),
    ("sis", |args| {
        sis_command(args);
        Ok(Value::Null)
    }),
    ("rm", |args| {
        if let Some(path) = args.get(0) {
            let metadata = std::fs::metadata(path).map_err(|e| RuntimeError::IOError(e, 0..0))?;
            if metadata.is_dir() {
                std::fs::remove_dir_all(path).map_err(|e| RuntimeError::IOError(e, 0..0))?;
            } else {
                std::fs::remove_file(path).map_err(|e| RuntimeError::IOError(e, 0..0))?;
            }
            Ok(Value::Null)
        } else {
            Err(RuntimeError::InvalidArgument(
                "Missing argument for rm".to_string(),
                0..0,
            ))
        }
    }),
    ("cp", |args| {
        if let (Some(src), Some(dest)) = (args.get(0), args.get(1)) {
            let metadata = std::fs::metadata(src).map_err(|e| RuntimeError::IOError(e, 0..0))?;
            if metadata.is_dir() {
                std::fs::create_dir_all(dest).map_err(|e| RuntimeError::IOError(e, 0..0))?;
                for entry in std::fs::read_dir(src).map_err(|e| RuntimeError::IOError(e, 0..0))? {
                    let entry = entry.map_err(|e| RuntimeError::IOError(e, 0..0))?;
                    let file_name = entry.file_name();
                    let dest_path = std::path::Path::new(dest).join(file_name);
                    std::fs::copy(entry.path(), dest_path)
                        .map_err(|e| RuntimeError::IOError(e, 0..0))?;
                }
            } else {
                std::fs::copy(src, dest).map_err(|e| RuntimeError::IOError(e, 0..0))?;
            }
            Ok(Value::Null)
        } else {
            Err(RuntimeError::InvalidArgument(
                "Missing arguments for cp".to_string(),
                0..0,
            ))
        }
    }),
    ("wipe", |args| {
        
        print!("\x1B[2J\x1B[H");
        io::stdout().flush().unwrap();
        Ok(Value::Null)  
    }),
    ("mv", |args| {
        if let (Some(src), Some(dest)) = (args.get(0), args.get(1)) {
            std::fs::rename(src, dest).map_err(|e| RuntimeError::IOError(e, 0..0))?;
            Ok(Value::Null)
        } else {
            Err(RuntimeError::InvalidArgument(
                "Missing arguments for mv".to_string(),
                0..0,
            ))
        }
    }),
    ("donkey", |args: Vec<String>| {
        use std::fs::File;
        use std::io::{self, BufRead, BufReader};
        
        use crossterm::{
            event::{
                self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEventKind,
                MouseEventKind,
            },
            execute,
            terminal::{
                EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
            },
        };
        use ratatui::{
            Terminal,
            backend::CrosstermBackend,
            layout::{Alignment, Constraint, Direction, Layout},
            style::{Color, Style},
            text::{Line, Span},
            widgets::{Block, Borders, Paragraph},
        };

        let mut files = Vec::new();
        let mut print_line_numbers = false;

        for arg in &args {
            if arg == "--number" || arg == "-n" {
                print_line_numbers = true;
            } else {
                files.push(arg.clone());
            }
        }

        let mut raw_lines = Vec::new();
        let mut content = Vec::new();
        let filename = if files.is_empty() {
            "[stdin]".to_string()
        } else {
            files.join(", ")
        };

        if files.is_empty() {
            let stdin = io::stdin();
            let reader = stdin.lock();
            for (idx, line) in reader.lines().enumerate() {
                if let Ok(text) = line {
                    raw_lines.push(text.clone());
                    if print_line_numbers {
                        let line_number = format!("{:^6}", idx + 1);
                        content.push(Line::from(vec![
                            Span::styled(line_number, Style::default().fg(Color::Blue)),
                            Span::raw(format!("\t{}", text)),
                        ]));
                    } else {
                        content.push(Line::from(Span::raw(text)));
                    }
                }
            }
        } else {
            for fname in &files {
                raw_lines.push(fname.clone());
                content.push(Line::from(vec![Span::styled(
                    fname.clone(),
                    Style::default().bg(Color::Blue).fg(Color::Black),
                )]));
                content.push(Line::from(""));
                if let Ok(file) = File::open(fname) {
                    let reader = BufReader::new(file);
                    for (idx, line) in reader.lines().enumerate() {
                        if let Ok(text) = line {
                            raw_lines.push(text.clone());
                            if print_line_numbers {
                                let line_number = format!("{:^6}", idx + 1);
                                content.push(Line::from(vec![
                                    Span::styled(line_number, Style::default().fg(Color::Blue)),
                                    Span::raw(format!("\t{}", text)),
                                ]));
                            } else {
                                content.push(Line::from(Span::raw(text)));
                            }
                        }
                    }
                }
            }
        }

        if content.is_empty() {
            println!("🫏 donkey: nothing to display!");
            return Ok(Value::Null);
        }

        enable_raw_mode().expect("donkey: failed to enable raw mode");
        let mut stdout = std::io::stdout();
        execute!(stdout, EnterAlternateScreen, EnableMouseCapture)
            .expect("donkey: failed to enter alt screen");
        let backend = CrosstermBackend::new(stdout);
        let mut terminal = Terminal::new(backend).expect("donkey: failed to create terminal");

        let mut scroll: u16 = 0;
        let mut search_term = String::new();
        let mut matches = Vec::new();
        let mut current_match_idx = 0;
        let mut input_mode = false;

        loop {
            let total_lines = content.len().max(1);
            let current_line = scroll.min(total_lines as u16) as usize;
            let percent = (current_line * 100) / total_lines;
            let bar_length = 20;
            let filled = (bar_length * percent) / 100;
            let progress_bar = format!("{}{}", "█".repeat(filled), "░".repeat(bar_length - filled));

            let mut highlighted_content = content.clone();

            if !search_term.is_empty() {
                matches = raw_lines
                    .iter()
                    .enumerate()
                    .filter(|(_, line)| line.contains(&search_term))
                    .map(|(i, _)| i)
                    .collect();

                for &line_idx in &matches {
                    if line_idx < highlighted_content.len() {
                        highlighted_content[line_idx] = Line::from(Span::styled(
                            format!("{}", raw_lines[line_idx]),
                            Style::new().fg(Color::Yellow).bg(Color::Cyan),
                        ));
                    }
                }

                if !matches.is_empty() {
                    let line_to_scroll = matches[current_match_idx].saturating_sub(1);
                    scroll = line_to_scroll as u16;
                }
            }

            let title = if !search_term.is_empty() {
                format!(
                    "Donkey 🫏 - /{} ({}/{}) [q]:Quit [n/N]:Next/Prev [←/→]:Scroll10",
                    search_term,
                    current_match_idx + 1,
                    matches.len()
                )
            } else {
                format!("Donkey 🫏 - [q]: Quit, [↑↓]: Scroll, [←/→]: Scroll10, [/]:Search")
            };

            terminal
                .draw(|f| {
                    let chunks = Layout::default()
                        .direction(Direction::Vertical)
                        .constraints([Constraint::Min(1), Constraint::Length(2)])
                        .split(f.area());

                    let main = Paragraph::new(highlighted_content.clone())
                        .block(Block::default().title(title).borders(Borders::ALL))
                        .alignment(Alignment::Left)
                        .scroll((scroll, 0));
                    f.render_widget(main, chunks[0]);

                    let footer = Paragraph::new(Line::from(vec![
                        Span::raw(format!(
                            "{} | line {}/{} | {}% ",
                            filename, current_line, total_lines, percent
                        )),
                        Span::styled(progress_bar, Style::default().fg(Color::Green)),
                    ]))
                    .alignment(Alignment::Center);
                    f.render_widget(footer, chunks[1]);
                })
                .unwrap();

            if event::poll(std::time::Duration::from_millis(200)).unwrap() {
                match event::read().unwrap() {
                    Event::Key(key) if key.kind == KeyEventKind::Press => {
                        match (input_mode, key.code) {
                            (true, KeyCode::Enter) => input_mode = false,
                            (true, KeyCode::Char(c)) => search_term.push(c),
                            (true, KeyCode::Backspace) => {
                                search_term.pop();
                            }
                            (true, KeyCode::Esc) => {
                                input_mode = false;
                            }
                            (_, KeyCode::Char('/')) => {
                                search_term.clear();
                                current_match_idx = 0;
                                input_mode = true;
                            }
                            (_, KeyCode::Char('q')) => break,
                            (_, KeyCode::Down) => scroll += 1,
                            (_, KeyCode::Up) => {
                                if scroll > 0 {
                                    scroll -= 1
                                }
                            }
                            (_, KeyCode::Left) => scroll += 10,
                            (_, KeyCode::Right) => scroll = scroll.saturating_sub(10),
                            (_, KeyCode::Char('n')) => {
                                if !matches.is_empty() {
                                    current_match_idx = (current_match_idx + 1) % matches.len();
                                }
                            }
                            (_, KeyCode::Char('N')) => {
                                if !matches.is_empty() {
                                    if current_match_idx == 0 {
                                        current_match_idx = matches.len() - 1;
                                    } else {
                                        current_match_idx -= 1;
                                    }
                                }
                            }
                            _ => {}
                        }
                    }
                    Event::Mouse(me) => match me.kind {
                        MouseEventKind::ScrollUp => {
                            if scroll > 0 {
                                scroll -= 1
                            }
                        }
                        MouseEventKind::ScrollDown => scroll += 1,
                        _ => {}
                    },
                    _ => {}
                }
            }
        }

        disable_raw_mode().expect("donkey: failed to disable raw mode");
        execute!(
            terminal.backend_mut(),
            LeaveAlternateScreen,
            DisableMouseCapture
        )
        .expect("donkey: failed to leave alt screen");
        terminal
            .show_cursor()
            .expect("donkey: failed to show cursor");

        Ok(Value::Null)
    }),
    ("touch", |args| {
        if let Some(path) = args.get(0) {
            if std::fs::metadata(path).is_ok() {
                let now = filetime::FileTime::now();
                filetime::set_file_times(path, now, now)
                    .map_err(|e| RuntimeError::IOError(e, 0..0))?;
            } else {
                std::fs::File::create(path).map_err(|e| RuntimeError::IOError(e, 0..0))?;
            }
            Ok(Value::Null)
        } else {
            Err(RuntimeError::InvalidArgument(
                "Missing argument for touch".to_string(),
                0..0,
            ))
        }
    }),
    ("envin", |args| unsafe {
        if let Some(k) = args.get(0) {
            if let Some(v) = args.get(1) {
                let key = k.to_string();
                
                
                let value = v.to_string();
                
                
                if let Some(p) = args.get(2) {
                    if p == "-p" {
                        match set_env_var_permanent(&*key, &*value) {
                            Ok(_) => {}
                            Err(e) => {
                                eprintln!("{}", e)
                            }
                        };
                    };
                    Ok(Value::Null)
                } else {
                    std::env::set_var(key, value); 
                    Ok(Value::Null)
                }
            } else {
                Err(RuntimeError::InvalidArgument(
                    "Missing argument for export.".to_string(),
                    0..0,
                ))
            }
        } else {
            Err(RuntimeError::InvalidArgument(
                "Missing argument for export.".to_string(),
                0..0,
            ))
        }
    }),
    ("envout", |args| unsafe {
        if let Some(k) = args.get(0) {
            let key = k.clone();
            
            
            if std::env::var(key.clone()).is_ok() {
                if let Some(p) = args.get(1) {
                    if p == "-p" {
                        match unset_env_var_permanent(&*key) {
                            Ok(_) => {}
                            Err(e) => {
                                eprintln!("{}", e)
                            }
                        };
                    };
                    Ok(Value::Null)
                } else {
                    std::env::remove_var(key.clone()); 
                    Ok(Value::Null)
                }
            } else {
                Err(RuntimeError::InvalidArgument(
                    format!("Environment variable '{}' not found.", key),
                    0..0,
                ))
            }
        } else {
            Err(RuntimeError::InvalidArgument(
                "Missing argument for envout.".to_string(),
                0..0,
            ))
        }
    }),
    ("envck", |args| {
        if let Some(key) = args.get(0) {
            if std::env::var(key).is_ok() {
                let env = std::env::var(key).unwrap();
                println!("{}", env);
                Ok(Value::Null)
            } else {
                Err(RuntimeError::InvalidArgument(
                    format!("Environment variable '{}' not found.", key),
                    0..0,
                ))
            }
        } else {
            Err(RuntimeError::InvalidArgument(
                "Missing argument for envout.".to_string(),
                0..0,
            ))
        }
    }),
    ("eval", |args| {
        let mut command = args.join(" "); 
        command.pop();
        command.remove(0);
        
        return Ok(sandboxed_eval(command.as_str(), None));
    }),
];

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Value::Str(s) => write!(f, "{}", s),
            Value::Number(n) => write!(f, "{}", n),
            Value::Bool(b) => write!(f, "{}", b),
            z => {
                write!(f, "{}", z.type_name().to_string())
            }
        }
    }
}



#[derive(Debug)]
pub enum RuntimeError {
    CommandNotFound(String, Range<usize>),
    IOError(std::io::Error, Range<usize>),
    VariableNotFound(String, Range<usize>),
    InvalidArgument(String, Range<usize>),
    ExecutionFailed(String, Range<usize>),
}
impl RuntimeError {
    pub fn span(&self) -> Range<usize> {
        match self {
            RuntimeError::CommandNotFound(_, span) => span.clone(),
            RuntimeError::IOError(_, span) => span.clone(),
            RuntimeError::VariableNotFound(_, span) => span.clone(),
            RuntimeError::InvalidArgument(_, span) => span.clone(),
            RuntimeError::ExecutionFailed(_, span) => span.clone(),
        }
    }
}






impl fmt::Display for RuntimeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RuntimeError::CommandNotFound(cmd, _) => write!(f, "Command not found: {}", cmd),
            RuntimeError::IOError(e, _) => write!(f, "IO error: {}", e),
            RuntimeError::VariableNotFound(var, _) => write!(f, "Variable not found: {}", var),
            RuntimeError::InvalidArgument(msg, _) => write!(f, "Invalid argument: {}", msg),
            RuntimeError::ExecutionFailed(msg, _) => write!(f, "Execution failed: {}", msg),
        }
    }
}

impl std::error::Error for RuntimeError {}

#[derive(Debug)]
pub enum ExecControl {
    None,          
    Break,         
    Continue,      
    Return(Value), 
}


pub type NativeFn = fn(Vec<Value>, Arc<Mutex<Environment>>) -> Result<Value, RuntimeError>;



#[derive(Clone)]
pub enum FunctionValue {
    UserDefined {
        params: Vec<String>,
        body: Vec<Stmt>,
        env: Arc<Mutex<Environment>>,
        is_async: bool,
    },
    Native {
        params: Vec<String>,
        func: NativeFn,
        name: String,
    },
}

impl PartialOrd for Value {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        match (self, other) {
            (Value::Number(a), Value::Number(b)) => a.partial_cmp(b),
            (Value::Str(a), Value::Str(b)) => a.partial_cmp(b),
            (Value::Bool(a), Value::Bool(b)) => a.partial_cmp(b),
            _ => None, 
        }
    }
}

impl FunctionValue {
    pub fn call(
        &self,
        args: Vec<Value>,
        env: Arc<Mutex<Environment>>,
        span: Range<usize>,
    ) -> Result<Value, RuntimeError> {
        match self {
            FunctionValue::UserDefined {
                params, body, env,..
            } => {
                let mut local_env = env.lock().unwrap().clone(); 
                for (param, arg) in params.iter().zip(args.into_iter()) {
                    local_env.define(param.clone(), arg); 
                }

                let mut interpreter = Interpreter {
                    env: Arc::new(Mutex::new(local_env)),
                    exports: HashMap::new(),
                };

                
                for stmt in body.iter() {
                    match interpreter.execute(stmt.clone(), stmt.span_is())? {
                        ExecControl::None => continue,
                        ExecControl::Return(result) => return Ok(result),
                        _ => (),
                    }
                }

                Ok(Value::Null)
            }
            FunctionValue::Native { func, .. } => {
                (func)(args, env).map_err(|e| RuntimeError::ExecutionFailed(e.to_string(), span))
            }
        }
    }
}


#[derive(Clone)]
pub struct RuntimeCommand {
    pub name: String,
    pub body: Vec<Stmt>,
}

pub enum Value {
    Command(RuntimeCommand),
    File(Arc<Mutex<std::fs::File>>), 
    Number(f64),
    Str(String),
    Bool(bool),
    Null,                                      
    Array(Arc<Mutex<Vec<Value>>>),             
    Object(Arc<Mutex<HashMap<String, Value>>>),
    Function(Arc<FunctionValue>),             
    NativeFunction(Arc<NativeFn>),             

    Future(Arc<Mutex<Pin<Box<dyn Future<Output = Result<Value, RuntimeError>> + Send + 'static>>>>),
                                                                                                    
}
impl Clone for Value {
    fn clone(&self) -> Self {
        match self {
            Value::Number(n) => Value::Number(*n),
            Value::Str(s) => Value::Str(s.clone()),
            Value::Bool(b) => Value::Bool(*b),
            Value::Null => Value::Null,
            Value::Array(arr) => Value::Array(Arc::clone(arr)),
            Value::Object(obj) => Value::Object(Arc::clone(obj)),
            Value::Function(f) => Value::Function(Arc::clone(f)),
            Value::NativeFunction(nf) => Value::NativeFunction(Arc::clone(nf)),
            Value::Future(fut_arc) => Value::Future(fut_arc.clone()),
            Value::File(x) => Value::File(x.clone()),
            Value::Command(runtime_command) => Value::Command(runtime_command.clone()),
        }
    }
}

impl Value {
    pub fn deep_clone(&self) -> Value {
        match self {
            Value::Null => Value::Null,
            Value::Bool(b) => Value::Bool(*b),
            Value::Number(n) => Value::Number(*n),
            Value::Str(s) => Value::Str(s.clone()),
            Value::Array(arr) => {
                        let cloned_items = arr.lock().unwrap()
                            .iter()
                            .map(|v| v.deep_clone())
                            .collect::<Vec<_>>();
                        Value::Array(Arc::new(Mutex::new(cloned_items)))
                    }
            Value::Object(obj) => {
                        let cloned_map = obj.lock().unwrap()
                            .iter()
                            .map(|(k, v)| (k.clone(), v.deep_clone()))
                            .collect::<HashMap<_, _>>();
                        Value::Object(Arc::new(Mutex::new(cloned_map)))
                    }
            Value::Function(f) => Value::Function(f.clone()),
            Value::NativeFunction(f) => Value::NativeFunction(f.clone()),
            Value::File(f) => {
                    
                    
                        Value::File(f.clone())
                    }
            Value::Future(fut) => {
                    
                    
                        Value::Future(fut.clone())
                    }
            Value::Command(runtime_command) => Value::Command(runtime_command.clone()),
        }
    }

    pub fn is_truthy(&self) -> bool {
        match self {
            Value::Bool(b) => *b,
            Value::Null => false,
            Value::Number(n) => *n != 0.0,
            Value::Str(s) => !s.is_empty(),
            Value::Array(arr) => !arr.lock().unwrap().borrow().is_empty(),
            Value::Object(obj) => !obj.lock().unwrap().borrow().is_empty(),
            Value::Function(_) | Value::NativeFunction(_) => true,
            Value::Future(_) => true,
            Value::File(_) => true,
            Value::Command(_) => true
        }
    }

    pub fn type_name(&self) -> &'static str {
        match self {
            Value::Number(_) => "number",
            Value::Str(_) => "string",
            Value::Bool(_) => "bool",
            Value::Null => "null",
            Value::Array(_) => "array",
            Value::Object(_) => "object",
            Value::Function(_) => "function",
            Value::NativeFunction(_) => "native_function",
            Value::Future(_) => "async_function",
            Value::File(_) => "file",
            Value::Command(runtime_command) => "command",
        }
    }
    pub fn to_string_value(&self, span: Range<usize>) -> Result<String, RuntimeError> {
        match self {
            Value::Str(s) => Ok(s.clone()),
            Value::Number(n) => Ok(n.to_string()),
            Value::Bool(b) => Ok(b.to_string()),
            
            Value::Null => Ok("null".to_string()),
            Value::Array(x) => {
                let locked = x.lock().unwrap().clone();
                let mut items = "[".to_string();
                for val in locked {
                    items.push_str(val.to_string_value(span.clone())?.as_str());
                    items.push_str(", ");
                }
                items.push_str("]");
                Ok(items)
            }
            Value::Object(x) => {
                let locked = x.lock().unwrap().clone();
                let mut items = "{".to_string();
                for val in locked {
                    items.push_str(val.0.as_str());
                    items.push_str(" : ");
                    items.push_str(val.1.to_string_value(span.clone())?.as_str());
                    items.push_str(", ");
                }
                items.push_str("}");
                Ok(items)
            }
            Value::Function(_) => Ok("function".to_string()),
            Value::Command(_) => Ok("command".to_string()),
            Value::NativeFunction(_) => Ok("native_function".to_string()),
            Value::Future(_) => Ok( "async_function".to_string()),
            Value::File(_) => Ok("file".to_string()),
        }
    }
}

impl std::fmt::Debug for Value {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Value::Number(n) => write!(f, "Number({})", n),
            Value::Str(s) => write!(f, "Str({:?})", s),
            Value::Bool(b) => write!(f, "Bool({})", b),
            Value::Null => write!(f, "Null"),
            Value::Array(arr) => {
                write!(f, "Array({:?})", arr.lock().unwrap())
            }
            Value::Object(obj) => {
                write!(f, "Object({:?})", obj.lock().unwrap())
            }
            Value::Function(_) => write!(f, "Function(...)"),
            Value::Command(_) => write!(f, "Command(...)"),
            Value::NativeFunction(_) => write!(f, "NativeFunction(...)"),
            Value::Future(_) => write!(f, "AsyncFunction(...)"),
            Value::File(_) => write!(f, "File(...)"),
        }
    }
}

#[derive(Clone)]
pub struct Interpreter {
    pub env: Arc<Mutex<Environment>>,
    pub exports: HashMap<String, Value>,
}

impl PartialEq for Value {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Value::Number(a), Value::Number(b)) => a == b,
            (Value::Str(a), Value::Str(b)) => a == b,
            (Value::Bool(a), Value::Bool(b)) => a == b,
            (Value::Null, Value::Null) => true,

            (Value::Array(a_rc), Value::Array(b_rc)) => {
                let a = {
                    let x = a_rc.lock().unwrap();
                    x.clone()
                };
                let b = {
                    let x = b_rc.lock().unwrap();
                    x.clone()
                };
                if a.len() != b.len() {
                    return false;
                }
                for (item_a, item_b) in a.iter().zip(b.iter()) {
                    if item_a != item_b {
                        return false;
                    }
                }
                true
            }

            (Value::Object(a_rc), Value::Object(b_rc)) => {
                let a = {
                    let x = a_rc.lock().unwrap();
                    x.clone()
                };
                let b = {
                    let x = b_rc.lock().unwrap();
                    x.clone()
                };

                if a.len() != b.len() {
                    return false;
                }

                for (key, val_a) in a.iter() {
                    match b.get(key) {
                        Some(val_b) => {
                            if val_a != val_b {
                                return false;
                            }
                        }
                        None => return false,
                    }
                }
                true
            }

            (Value::Function(a_rc), Value::Function(b_rc)) => {
                
                Arc::ptr_eq(a_rc, b_rc)
            }

            (Value::NativeFunction(a_rc), Value::NativeFunction(b_rc)) => {
                
                Arc::ptr_eq(a_rc, b_rc)
            }

            _ => false, 
        }
    }
}

impl Interpreter {
    pub fn new() -> Self {
        Self {
            env: Arc::new(Mutex::new(Environment::new())),
            exports: HashMap::new(),
        }
    }

    
    pub fn interpret(
        &mut self,
        stmts: Vec<Stmt>,
        _span: Range<usize>,
    ) -> Result<Option<Value>, RuntimeError> {
        
        
        
        for stmt in stmts {
            
            match self.execute(stmt.clone(), stmt.span_is())? {
                ExecControl::Return(val) => return Ok(Some(val)),
                _ => (),
            }
        }
        Ok(None)
    }

    
    pub fn execute(&mut self, stmt: Stmt, span: Range<usize>) -> Result<ExecControl, RuntimeError> {
        
        match stmt {
            Stmt::Command_Def { name, body, .. } => {
                        let cmd = RuntimeCommand { name: name.clone(), body };
                        self.env.lock().unwrap().define(name, Value::Command(cmd));
                        Ok(ExecControl::None)
            }

            Stmt::Expr { expr, span } => {
                self.eval(expr, span)?;
                Ok(ExecControl::None)
            }

            Stmt::Let {
                name, init, span, ..
            } => {
                let val = if let Some(expr) = init {
                    self.eval(expr, span.clone())?
                } else {
                    Value::Null
                };
                {
                    match self.env.lock().unwrap().define(name, val) {
                        Ok(_) => {Ok::<(),RuntimeError>(())}
                        Err(x) => {
                            return Err(RuntimeError::ExecutionFailed(x.to_string(),span.clone()))
                        }
                    };
                }
                Ok(ExecControl::None)
            }

            Stmt::Set {
                name, init, span, ..
            } => {
                let val = if let Some(expr) = init {
                    self.eval(expr, span.clone())?
                } else {
                    Value::Null
                };
                {
                    self.env.lock().unwrap().assign(&*name, val, span)?;
                }
                Ok(ExecControl::None)
            }

            Stmt::Block { stmts, .. } => {
                let new_env = Arc::new(Mutex::new(Environment::new_enclosed(self.env.clone())));
                let mut inner = Interpreter { env: new_env,exports: self.exports.clone() };
                for stmt in stmts {
                    match inner.execute(stmt.clone(), stmt.clone().span_is())? {
                        ExecControl::None => (),
                        control => return Ok(control),
                    }
                }
                Ok(ExecControl::None)
            }

            Stmt::Return { value, span } => {
                let val = if let Some(expr) = value {
                    self.eval(expr, span)?
                } else {
                    Value::Null
                };
                Ok(ExecControl::Return(val))
            }

            Stmt::If {
                cond,
                body,
                else_body,
                span,
            } => {
                let cond_val = self.eval(cond, span.clone())?;
                if cond_val.is_truthy() {
                    self.execute(
                        Stmt::Block {
                            stmts: body,
                            span: span.clone(),
                        },
                        span.clone(),
                    )
                } else if let Some(else_body) = else_body {
                    self.execute(
                        Stmt::Block {
                            stmts: else_body,
                            span: span.clone(),
                        },
                        span.clone(),
                    )
                } else {
                    Ok(ExecControl::None)
                }
            }

            Stmt::While { cond, body, span } => {
                loop {
                    let cond_val = self.eval(cond.clone(), span.clone())?;
                    
                    
                    if !cond_val.is_truthy() {
                        break;
                    }
                    match self.execute(
                        Stmt::Block {
                            stmts: body.clone(),
                            span: span.clone(),
                        },
                        span.clone(),
                    ) {
                        Ok(x) => match x {
                            ExecControl::Break => break,
                            ExecControl::Continue => continue,
                            ExecControl::Return(val) => return Ok(ExecControl::Return(val)),
                            ExecControl::None => (),
                        },
                        Err(e) => {
                            return Err(e);
                        }
                    }
                }
                Ok(ExecControl::None)
            }

            Stmt::Break { span: _ } => Ok(ExecControl::Break),

            Stmt::Continue { span: _ } => Ok(ExecControl::Continue),

            
            Stmt::For {
                var,
                iterable,
                body,
                span,
            } => {
                
                let iterable_val = self.eval(iterable, span.clone())?;

                
                if let Value::Array(arr_rc) = iterable_val {
                    
                    let arr = {
                        let guard = arr_rc.lock().unwrap();
                        guard.clone()
                    };

                    for item in arr.into_iter() {
                        
                        {
                            match self.env.lock().unwrap().define(var.clone(), item.clone()) {
                                Ok(_) => {Ok::<(),RuntimeError>(())}
                                Err(x) => {
                                    return Err(RuntimeError::ExecutionFailed(x.to_string(),span.clone()))
                                }
                            };
                        }

                        
                        match self.execute(
                            Stmt::Block {
                                stmts: body.clone(),
                                span: span.clone(),
                            },
                            span.clone(),
                        ) {
                            Ok(control) => match control {
                                ExecControl::Break => break,
                                ExecControl::Continue => continue,
                                ExecControl::Return(val) => return Ok(ExecControl::Return(val)),
                                ExecControl::None => (),
                            },
                            Err(e) => return Err(e),
                        }
                    }
                    Ok(ExecControl::None)
                } else {
                    Err(RuntimeError::ExecutionFailed(
                        "For loop expects iterable value".to_string(),
                        span,
                    ))
                }
            }
            Stmt::Function { _fn } => {
                let built_in = BUILTIN_FUNCTIONS_.contains(&&*_fn.clone().name);
                if !built_in {
                    let param_names: Vec<String> = _fn
                        .clone()
                        .params
                        .iter()
                        .map(|(name, _)| name.clone())
                        .collect();

                    let func = FunctionValue::UserDefined {
                        params: param_names,
                        body: _fn.clone().body,
                        env: self.env.clone(),
                        is_async: _fn.clone().is_async,
                    };
                    {
                        let define = self.env
                            .lock()
                            .unwrap()
                            .define(_fn.clone().name, Value::Function(Arc::new(func)));

                        match define {
                            Ok(_) => {Ok::<(),RuntimeError>(())}
                            Err(x) => {
                                return Err(RuntimeError::ExecutionFailed(x.to_string(),span.clone()))
                            }
                        };
                    }
                    Ok(ExecControl::None)
                } else {
                    let param_names: Vec<String> = _fn
                        .clone()
                        .params
                        .iter()
                        .map(|(name, _)| name.clone())
                        .collect();

                    let func = FunctionValue::Native {
                        params: param_names,
                        name: _fn.clone().name,
                        func: _fn.clone().builtin.unwrap(),
                    };
                    {
                        let define = self.env
                            .lock()
                            .unwrap()
                            .define(_fn.clone().name, Value::Function(Arc::new(func)));

                        match define {
                            Ok(_) => {Ok::<(),RuntimeError>(())}
                            Err(x) => {
                                return Err(RuntimeError::ExecutionFailed(x.to_string(),span.clone()))
                            }
                        };
                    }
                    Ok(ExecControl::None)
                }
            }
            Stmt::Switch {
                expr,
                cases,
                default,
                span,
                ..
            } => {
                let val = self.eval(expr, span.clone())?;

                for (pattern, stmts) in cases.iter() {
                    let mut arm_env = Environment::new_enclosed(self.env.clone());
                    if match_pattern(pattern, &val, &mut arm_env) {
                        let mut switch_interpreter = Interpreter {
                            env: Arc::new(Mutex::new(arm_env)),
                            exports: self.exports.clone(),
                            
                        };

                        match switch_interpreter.interpret(stmts.clone(), span.clone())? {
                            Some(ret_val) => return Ok(ExecControl::Return(ret_val)),
                            None => return Ok(ExecControl::None),
                        }
                    }
                }

                if let Some(default_stmts) = default {
                    self.execute(
                        Stmt::Block {
                            stmts: default_stmts,
                            span: span.clone(),
                        },
                        span.clone(),
                    )
                } else {
                    Ok(ExecControl::None)
                }
            }
            Stmt::Command {
                name,
                args,
                redirects,
                span,
            } => {
                let passed_args_vec  = args.clone();
                let mut env = self.env.lock().unwrap();
                if env.get(&name, span.clone()).is_ok() {
                    let cmd = env.get(&name,span.clone())
                        .map_err(|e| RuntimeError::CommandNotFound(name.to_string(),span.clone()))?;
                    if let Value::Command(RuntimeCommand { name, body }) = cmd {
                        
                        let mut iter = passed_args_vec.clone().into_iter();
                        let mut i = iter.next();
                        while let Some(i_val) = i.as_ref() {
                            let dash = i_val.starts_with("-");
                            let dashdash = i_val.starts_with("--");
                            let at = i_val.starts_with("@");
                            let mut i_val_clone = i_val.clone();
                            if dashdash {i_val_clone.remove(0);i_val_clone.remove(0);} else if dash || at {i_val_clone.remove(0);};
                            if dash || dashdash || at {
                                let i_next = iter.next();
                                if let Some(next_val) = i_next {
                                    let dash = next_val.starts_with("-");
                                    let dashdash = next_val.starts_with("--");
                                    let at = next_val.starts_with("@");
                                    if dash || dashdash || at {
                                        env.define(i_val_clone.clone(), Value::Bool(true))?;
                                        i = Some(next_val);
                                    } else {
                                        let is_val = env.get(&next_val.clone(), span.clone());
                                        if is_val.is_err() {   
                                            env.define(i_val_clone.clone(), Value::Str(next_val))?;
                                        }else{
                                            env.define(i_val_clone.clone(), is_val.unwrap())?;
                                        }
                                        i = iter.next();
                                    }
                                }else{
                                    env.define(i_val_clone.clone(), Value::Bool(true))?;
                                    i = None;
                                } 
                            }
                        }
                        
                     
                    
                    let mut scope = Environment::new_enclosed(Arc::new(Mutex::new(env.clone())));

                    
                    
                    

                    
                    
                    

                    
                    
                    
                    

                    for stmt in body {
                        let mut inner = Interpreter { env: Arc::new(Mutex::new(scope.clone())),exports:self.exports.clone() };
                        
                        inner.clone().execute(stmt.clone(), span.clone())?;
                    }

                    return Ok(ExecControl::None)
                    }else{
                        return Err(RuntimeError::ExecutionFailed("Value must have been a command".to_string(), span.clone()))
                    };
                }else {

                    
                    let mut evaluated_args = Vec::new();

                for arg in args {
                    
                    if let Ok(val) = env.get(&arg,span.clone()) {
                        evaluated_args.push(val.clone());
                    } else {
                        
                        evaluated_args.push(Value::Str(arg.clone()));
                    }
                }
                
                let string_args = evaluated_args
                    .into_iter()
                    .map(|val| val.to_string())
                    .collect::<Vec<String>>();

                if let Some((_, builtin_func)) = BUILTIN_COMMANDS
                    .iter()
                    .find(|(cmd_name, _)| *cmd_name == name)
                {
                    
                    builtin_func(string_args)
                        .map_err(|e| RuntimeError::ExecutionFailed(e.to_string(), span))?;
                    Ok(ExecControl::None)
                } else {
                    
                    let _exit_code = self.clone().run_command(&name, &string_args, &redirects, span)?;
                    Ok(ExecControl::None)
                }
            }
            }


            Stmt::Ignore { .. } => Ok(ExecControl::None),
            Stmt::Call {
                callee,
                arguments,
                span,
            } => {
                
                let func_val = self.eval(*callee.clone(), span.clone())?;
                let mut arg_vals = Vec::new();
                for arg in arguments {
                    arg_vals.push(self.eval(arg, span.clone())?);
                }
                if let Value::Str(func_name) = func_val.clone() {
                    if let Some((_, builtin_func)) = BUILTIN_FUNCTIONS
                        .iter()
                        .find(|(name, _)| *name == func_name)
                    {
                        
                        return builtin_func(arg_vals)
                            .map(|value| {
                                if value.is_truthy() {
                                    ExecControl::Return(value)
                                } else {
                                    ExecControl::None
                                }
                            })
                            .map_err(|e| RuntimeError::ExecutionFailed(e.to_string(), span));
                    }
                }

                match func_val {
                    Value::Function(f) => self
                        .call_function(Value::Function(f), arg_vals, span.clone())
                        .map(|value| {
                            if value.is_truthy() {
                                ExecControl::Return(value)
                            } else {
                                ExecControl::None
                            }
                        }),
                    Value::NativeFunction(native_fn) => self
                        .call_function(Value::NativeFunction(native_fn), arg_vals, span.clone())
                        .map(|value| {
                            if value.is_truthy() {
                                ExecControl::Return(value)
                            } else {
                                ExecControl::None
                            }
                        }),
                    _ => Err(RuntimeError::InvalidArgument(
                        "Call on non-function value".into(),
                        span,
                    )),
                }
            }
            Stmt::BuiltinCommand { name, args, span } => {
                if let Some((_, builtin_func)) = BUILTIN_COMMANDS
                    .iter()
                    .find(|(cmd_name, _)| *cmd_name == name)
                {
                    
                    
                    builtin_func(args)
                        .map_err(|e| RuntimeError::ExecutionFailed(e.to_string(), span))?;
                    Ok(ExecControl::None)
                } else {
                    Err(RuntimeError::ExecutionFailed(
                        format!("Builtin command `{}` not found", name),
                        span,
                    ))
                }
            }
            Stmt::BuiltinFunction { name, args, span } => {
                let mut evaluated_args = Vec::new();
                for arg in args {
                    evaluated_args.push(self.eval(arg, span.clone())?);
                }

                if let Some((_, builtin_func)) = BUILTIN_FUNCTIONS
                    .iter()
                    .find(|(cmd_name, _)| *cmd_name == name)
                {
                    
                    builtin_func(evaluated_args)
                        .map_err(|e| RuntimeError::ExecutionFailed(e.to_string(), span))?;
                    Ok(ExecControl::None)
                } else {
                    Err(RuntimeError::ExecutionFailed(
                        format!("Builtin function `{}` not found", name),
                        span,
                    ))
                }
            }
            Stmt::Pipeline { pipeline, span } => {
                
                let commands = pipeline.0;
                let mut last_output = String::new();

                for command in commands {
                    let mut args = command.args.clone();
                    args.push(last_output);
                    
                    last_output = self.run_command_capture(
                        &command.name,
                        &*args,
                        &*command.redirects,
                        span.clone(),
                    )?;
                }
                println!("{}", last_output);
                Ok(ExecControl::None)
            }
            Stmt::Select {
                cases,
                default,
                expr,
                span,
            } => {
                let value = self.eval(expr, span.clone())?;
                for (case_expr, stmts) in cases.iter() {
                    let arm_env = Environment::new_enclosed(self.env.clone());
                    let case_value =
                        match_pattern(&case_expr.clone(), &value, &mut arm_env.clone());
                    if case_value {
                        let new_env =
                            Arc::new(Mutex::new(Environment::new_enclosed(self.env.clone())));
                        let mut inner = Interpreter { env: new_env,exports:self.exports.clone() };
                        for stmt in stmts {
                            match inner.execute(stmt.clone(), stmt.span_is())? {
                                ExecControl::Return(val) => return Ok(ExecControl::Return(val)),
                                ExecControl::Break => break,
                                ExecControl::Continue => continue,
                                ExecControl::None => (),
                            }
                        }
                        return Ok(ExecControl::None);
                    }
                }
                if let Some(default_stmts) = default {
                    self.execute(
                        Stmt::Block {
                            stmts: default_stmts,
                            span: span.clone(),
                        },
                        span.clone(),
                    )
                } else {
                    Ok(ExecControl::None)
                }
            }
            Stmt::Until { body, cond, span } => {
                loop {
                    let cond_val = self.eval(cond.clone(), span.clone())?;
                    if cond_val.is_truthy() {
                        break;
                    }
                    match self.execute(
                        Stmt::Block {
                            stmts: body.clone(),
                            span: span.clone(),
                        },
                        span.clone(),
                    ) {
                        Ok(ExecControl::Break) => break,
                        Ok(ExecControl::Continue) => continue,
                        Ok(ExecControl::Return(val)) => return Ok(ExecControl::Return(val)),
                        Ok(ExecControl::None) => (),
                        Err(e) => return Err(e),
                    }
                }
                Ok(ExecControl::None)
            }

            Stmt::TryCatch {
                try_block,
                catch_param,
                catch_block,
                span,
            } => {
                
                let mut try_env = self.env.clone();

                
                let result = (|| {
                    let block = Stmt::Block {
                        stmts: try_block,
                        span: span.clone(),
                    };
                    let x = self.execute(block.clone(), span.clone()); 
                    x
                })();

                if let Err(error) = result {
                    
                    let mut catch_env = Environment::new_enclosed(self.env.clone());
                    let define = catch_env.define(catch_param.clone().as_str(), Value::Str(error.to_string()));
                    match define {
                        Ok(_) => {Ok::<(),RuntimeError>(())}
                        Err(x) => {
                            return Err(RuntimeError::ExecutionFailed(x.to_string(),span.clone()))
                        }
                    };

                    let saved_env = self.env.clone();
                    self.env = Arc::new(Mutex::new(catch_env));

                    let block = Stmt::Block {
                        stmts: catch_block,
                        span: span.clone(),
                    };
                    let x = self.execute(block.clone(), span); 
                    
                    
                    

                    self.env = saved_env;
                }

                Ok(ExecControl::None)
            }
            Stmt::Import { path, spec, span } => {
                
                let module_env = self.eval_module(&path).map_err(|e| {
                    RuntimeError::ExecutionFailed(
                        format!("Failed to load module '{}': {}", path, e),
                        span.clone(),
                    )
                })?;

                
                match spec {
                    ImportSpec::Specific(specs) => {
                        for (name, alias) in specs {
                            let val = module_env.get(&name).ok_or_else(|| {
                                RuntimeError::ExecutionFailed(
                                    format!("Module '{}' has no export '{}'", path, name),
                                    span.clone(),
                                )
                            })?;
                            let final_name = alias.as_ref().unwrap_or(&name);
                            let define = self.env
                                .lock()
                                .unwrap()
                                .define(final_name.clone(), val.clone());

                            match define {
                                Ok(_) => {Ok::<(),RuntimeError>(())}
                                Err(x) => {
                                    return Err(RuntimeError::ExecutionFailed(x.to_string(),span.clone()))
                                }
                            };
                        }
                    }
                    ImportSpec::AllExcept(exceptions) => {
                        for (key, val) in &module_env {
                            if !exceptions.contains(key) {
                                let define = self.env.lock().unwrap().define(key.clone(), val.clone());
                                match define {
                                    Ok(_) => {Ok::<(),RuntimeError>(())}
                                    Err(x) => {
                                        return Err(RuntimeError::ExecutionFailed(x.to_string(),span.clone()))
                                    }
                                };
                            }
                        }
                    }
                    ImportSpec::All => {
                        for (key, val) in &module_env {
                            let define = self.env.lock().unwrap().define(key.clone(), val.clone());
                            match define {
                                Ok(_) => {Ok::<(),RuntimeError>(())}
                                Err(x) => {
                                    return Err(RuntimeError::ExecutionFailed(x.to_string(),span.clone()))
                                }
                            };
                        }
                    }
                    ImportSpec::Default => {
                        let val = module_env.get("default").ok_or_else(|| {
                            RuntimeError::ExecutionFailed(
                                format!("Module '{}' has no default export", path),
                                span.clone(),
                            )
                        })?;
                        let name = path.split('/').last().unwrap_or(&path).to_string();
                        self.env.lock().unwrap().define(name, val.clone());
                    }
                    ImportSpec::Namespace(ns) => {
                        let mut ns_obj = HashMap::new();
                        for (key, val) in &module_env {
                            ns_obj.insert(key.clone(), val.clone());
                        }
                        let define = self.env
                            .lock()
                            .unwrap()
                            .define(ns.clone(), Value::Object(Arc::new(Mutex::new(ns_obj)))); 
                        match define {
                            Ok(_) => {Ok::<(),RuntimeError>(())}
                            Err(x) => {
                                return Err(RuntimeError::ExecutionFailed(x.to_string(),span.clone()))
                            }
                        };
                    }
                }

                Ok(ExecControl::None)
            }

            Stmt::Export { spec, span } => {
                match spec {
                    ExportSpec::Specific(specs) => {
                        for (name, alias) in specs {
                            let val = self.env.lock().unwrap().get(&name, span.clone()).map_err(
                                |_| {
                                    RuntimeError::ExecutionFailed(
                                        format!("Cannot export '{}': not found in scope", name),
                                        span.clone(),
                                    )
                                },
                            )?;
                            let final_name = alias.as_ref().unwrap_or(&name);
                            self.exports.insert(final_name.clone(), val.clone());
                        }
                    }
                    ExportSpec::All => {
                        self.env.lock().unwrap().with_iter(|iter| {
                            for (name, val) in iter {
                                self.exports.insert(name.clone(), val.clone());
                            }
                        })

                    }
                    ExportSpec::Default(name) => {
                        let val =
                            self.env
                                .lock()
                                .unwrap()
                                .get(&name, span.clone())
                                .map_err(|_| {
                                    RuntimeError::ExecutionFailed(
                                        format!("Cannot export default '{}': not found", name),
                                        span.clone(),
                                    )
                                })?;
                        self.exports.insert("default".to_string(), val.clone());
                    }
                }

                Ok(ExecControl::None)
            }

            _ => Err(RuntimeError::ExecutionFailed(
                "Statement not implemented yet".to_string(),
                span,
            )),
            
            
        }
    }

    pub fn eval_module(&mut self, path: &str) -> Result<HashMap<String, Value>, RuntimeError> {
        let mut path = path.to_string();
        if path.starts_with("\"") {
            path.pop();
            path.remove(0);
        }
        if !path.clone().ends_with(".track") {
            return Err(RuntimeError::ExecutionFailed(
                format!("Invalid module file extension for '{}'. Expected '.track'", path.clone()),
                0..0,
            ));
        }
        
        let src = std::fs::read_to_string(path.clone()).map_err(|e| {
            RuntimeError::ExecutionFailed(format!("Failed to read module '{}': {}", path.clone(), e), 0..0)
        })?;

        
        
        
        
        
        
        
        
        
        let mut module_interpreter = eval_and_return_interpreter(&src,None);

        Ok(module_interpreter.get_exports()) 
    }

    fn run_command_capture(
        &mut self,
        program: &str,
        args: &[String],
        redirects: &[Redirect],
        span: Range<usize>,
    ) -> Result<String, RuntimeError> {
        let mut cmd = Command::new(current_exe().unwrap().to_str().unwrap().to_string());
        cmd.arg(program);
        cmd.args(args);
        for redirect in redirects {
            let filename_val = self.eval(redirect.clone().target, span.clone())?;
            let filename = filename_val.to_string_value(span.clone())?;
            let file = match redirect.kind {
                RedirectKind::Input => std::fs::File::open(&filename),
                RedirectKind::Output => std::fs::File::create(&filename),
                RedirectKind::OutputAppend => std::fs::OpenOptions::new()
                    .append(true)
                    .create(true)
                    .open(&filename),
            }
            .map_err(|e| RuntimeError::ExecutionFailed(e.to_string(), span.clone()))?;
            let stdio = std::process::Stdio::from(file);
            match redirect.fd {
                Some(0) | None if matches!(redirect.kind, RedirectKind::Input) => {
                    cmd.stdin(stdio);
                }
                Some(1) | None
                    if matches!(
                        redirect.kind,
                        RedirectKind::Output | RedirectKind::OutputAppend
                    ) =>
                {
                    cmd.stdout(stdio);
                }
                Some(2) => {
                    cmd.stderr(stdio);
                }
                Some(fd) => {
                    return Err(RuntimeError::ExecutionFailed(
                        format!("Unsupported FD: {}", fd),
                        span.clone(),
                    ));
                }
                _ => {
                    return Err(RuntimeError::ExecutionFailed(
                        "Unsupported FD".to_string(),
                        span.clone(),
                    ));
                }
            }
        }
        let output = cmd
            .output()
            .map_err(|e| RuntimeError::ExecutionFailed(e.to_string(), span.clone()))?;
        if !output.status.success() {
            return Err(RuntimeError::ExecutionFailed(
                format!("Command failed: {:?}", output.status),
                span.clone(),
            ));
        }
        let out_str = String::from_utf8(output.stdout)
            .map_err(|e| RuntimeError::ExecutionFailed(e.to_string(), span.clone()))?;
        Ok(out_str)
    }
    fn process_escapes(&self, input: &str, span: Range<usize>) -> Result<String, RuntimeError> {
        let mut output = String::with_capacity(input.len());
        let mut chars = input.chars().peekable();

        while let Some(c) = chars.next() {
            if c == '\\' {
                match chars.next() {
                    Some('n') => output.push('\n'),
                    Some('t') => output.push('\t'),
                    Some('r') => output.push('\r'),
                    Some('\\') => output.push('\\'),
                    Some('\"') => output.push('\"'),
                    Some('\'') => output.push('\''),
                    Some('0') => output.push('\0'),
                    Some('u') => {
                        if let Some('{') = chars.peek() {
                            chars.next(); 
                            let mut hex = String::new();
                            while let Some(&ch) = chars.peek() {
                                if ch == '}' {
                                    break;
                                }
                                hex.push(ch);
                                chars.next();
                            }
                            if chars.next() != Some('}') {
                                return Err(RuntimeError::ExecutionFailed(
                                    format!("Invalid Unicode escape"),
                                    span.clone(),
                                ));
                            }
                            if let Ok(codepoint) = u32::from_str_radix(&hex, 16) {
                                if let Some(ch) = std::char::from_u32(codepoint) {
                                    output.push(ch);
                                } else {
                                    return Err(RuntimeError::ExecutionFailed(
                                        format!("Invalid Unicode codepoint: {}", hex),
                                        span.clone(),
                                    ));
                                }
                            } else {
                                return Err(RuntimeError::ExecutionFailed(
                                    format!("Invalid hex in Unicode escape: {}", hex),
                                    span.clone(),
                                ));
                            }
                        } else {
                            return Err(RuntimeError::ExecutionFailed(
                                format!("Invalid Unicode escape"),
                                span.clone(),
                            ));
                        }
                    }
                    Some(unknown) => {
                        return Err(RuntimeError::ExecutionFailed(
                            format!("Unknown escape sequence: \\{}", unknown),
                            span.clone(),
                        ));
                    }
                    None => {
                        return Err(RuntimeError::ExecutionFailed(
                            "Incomplete escape sequence at end of string".to_string(),
                            span.clone(),
                        ));
                    }
                }
            } else {
                output.push(c);
            }
        }

        Ok(output)
    }
    
    pub fn eval(&mut self, expr: Expr, _span: Range<usize>) -> Result<Value, RuntimeError> {
        match expr {
            
            
            
            
            
            
            
            
            
            
            
            
            
            
            
            Expr::Number(n, _span) => Ok(Value::Number(n)),

            Expr::Str(s, span) => {
                let processed = self.process_command_substitution(&s, span.clone())?;
                let with_escapes = self.process_escapes(&processed, span)?;
                Ok(Value::Str(with_escapes))
            }
            Expr::Bool(b, _span) => Ok(Value::Bool(b)),

            Expr::Ident(name, span) => self.env.lock().unwrap().get(&name, span.clone()),

            Expr::Binary(lhs, op, rhs, span) => {
                let assignment = op == BinOp::Assign;
                let left = if assignment {
                    match *lhs {
                        Expr::Ident(x, _span) => Value::Str(x),
                        _ => Value::Str("x".to_string()),
                    }
                } else {
                    self.eval(*lhs, span.clone())?
                };
                let right = self.eval(*rhs, span.clone())?;
                self.eval_binary_op(left, op, right, span.clone())
            }

            Expr::Unary(op, expr, span) => {
                let val = self.eval(*expr, span.clone())?;
                self.eval_unary_op(op, val, span.clone())
            }

            Expr::Call {
                callee,
                arguments,
                span,
            } => {
                let func_val = self.eval(*callee.clone(), span.clone())?;
                let mut arg_vals = Vec::new();
                for arg in arguments {
                    arg_vals.push(self.eval(arg, span.clone())?);
                }
                if let Value::Str(func_name) = func_val.clone() {
                    if let Some((_, builtin_func)) = BUILTIN_FUNCTIONS
                        .iter()
                        .find(|(name, _)| *name == func_name)
                    {
                        
                        return builtin_func(arg_vals)
                            .map_err(|e| RuntimeError::ExecutionFailed(e.to_string(), span));
                    }
                }

                match func_val {
                    Value::Function(f) => {
                        if let FunctionValue::UserDefined { is_async, .. } = &*f {
                            if *is_async {
                                
                                return Ok(Value::Null);
                            } else {
                                
                                return self.call_function(
                                    Value::Function(f),
                                    arg_vals,
                                    span.clone(),
                                );
                            }
                        } else {
                            
                            let res =
                                self.call_function(Value::Function(f), arg_vals, span.clone());
                            match res {
                                Ok(x) => Ok(x),
                                Err(e) => match e {
                                    RuntimeError::CommandNotFound(e, _) => {
                                        Err(RuntimeError::CommandNotFound(e.to_string(), span))
                                    }
                                    RuntimeError::IOError(e, _) => {
                                        Err(RuntimeError::IOError(e, span))
                                    }
                                    RuntimeError::VariableNotFound(e, _) => {
                                        Err(RuntimeError::VariableNotFound(e.to_string(), span))
                                    }
                                    RuntimeError::InvalidArgument(e, _) => {
                                        Err(RuntimeError::InvalidArgument(e.to_string(), span))
                                    }
                                    RuntimeError::ExecutionFailed(e, _) => {
                                        Err(RuntimeError::ExecutionFailed(e.to_string(), span))
                                    }
                                },
                            }
                        }
                    }
                    Value::NativeFunction(native_fn) => {
                        return self.call_function(
                            Value::NativeFunction(native_fn),
                            arg_vals,
                            span.clone(),
                        );
                    }
                    _ => {
                        return Err(RuntimeError::InvalidArgument(
                            "Call on non-function value".into(),
                            span,
                        ));
                    }
                }
            }

            Expr::Array(exprs, span) => {
                
                let mut results = Vec::new();

                for arg in exprs {
                    let val = self.eval(arg, span.clone())?;
                    results.push(val);
                }
                Ok(Value::Array(Arc::new(Mutex::new(results))))
            }

            Expr::Object(fields, span) => {
                let mut map = HashMap::new();
                for (k, v) in fields {
                    map.insert(k, self.eval(v, span.clone())?);
                }
                Ok(Value::Object(Arc::new(Mutex::new(map))))
            }

            Expr::Paren(expr, span) => self.eval(*expr, span),

            Expr::Member { object, property, span, call } => {
                
                let object_val = self.eval(*object.clone(), span.clone())?;

                
                
                
                if let Value::Object(obj) = object_val {
                    let prop_val = obj.lock().unwrap().get(&property).unwrap_or(&Value::Null).clone();
                    if prop_val.clone() != Value::Null {
                        
                        if let Some(args) = call {
                            
                            let mut arg_vals = Vec::new();
                            for arg_expr in args {
                                arg_vals.push(self.eval(arg_expr, span.clone())?);
                            }

                            
                            match prop_val {
                                Value::Function(f) => {
                                    return self.call_function(Value::Function(f.clone()), arg_vals, span.clone());
                                }
                                Value::NativeFunction(native_fn) => {
                                    return self.call_function(Value::NativeFunction(native_fn.clone()), arg_vals, span.clone());
                                }
                                _ => {
                                    return Err(RuntimeError::InvalidArgument(
                                        "Called property is not a function".into(),
                                        span.clone(),
                                    ));
                                }
                            }
                        } else {
                            
                            Ok(prop_val.clone())
                        }
                    }else {
                        Err(RuntimeError::VariableNotFound(format!("Property '{}' not found", property), span.clone()))
                    }
                } else { 
                        Err(RuntimeError::ExecutionFailed(format!("'{}' is not an Object", object.clone().as_str()), span.clone()))
                }
            }

            Expr::Variable(name, span) => self.env.lock().unwrap().get(&name, span.clone()),

            Expr::CommandWithRedirect {
                command,
                args,
                redirects,
                span,
            } => {
                
                let program_val = self.eval(*command, span.clone())?;
                let program_str = program_val.to_string_value(span.clone())?; 

                
                let mut args_str = Vec::new();
                for arg_expr in args {
                    let val = self.eval(arg_expr, span.clone())?;
                    let s = val.to_string_value(span.clone())?;
                    args_str.push(s);
                }

                
                let mut cmd = std::process::Command::new(program_str);
                cmd.args(&args_str);

                
                for redirect in redirects {
                    
                    let filename_val = self.eval(redirect.clone().target, span.clone())?;
                    let filename = filename_val.to_string_value(span.clone())?;

                    
                    let file = match redirect.kind {
                        RedirectKind::Input => std::fs::File::open(&filename),
                        RedirectKind::Output => std::fs::File::create(&filename),
                        RedirectKind::OutputAppend => std::fs::OpenOptions::new()
                            .append(true)
                            .create(true)
                            .open(&filename),
                    }
                    .map_err(|e| RuntimeError::ExecutionFailed(e.to_string(), span.clone()))?;

                    let stdio = std::process::Stdio::from(file);

                    
                    match redirect.fd {
                        Some(0) | None if matches!(redirect.kind, RedirectKind::Input) => {
                            cmd.stdin(stdio);
                        }
                        Some(1) | None
                            if matches!(
                                redirect.kind,
                                RedirectKind::Output | RedirectKind::OutputAppend
                            ) =>
                        {
                            cmd.stdout(stdio);
                        }
                        Some(2) => {
                            cmd.stderr(stdio);
                        }
                        Some(fd) => {
                            return Err(RuntimeError::VariableNotFound(
                                format!("Unsupported file descriptor for redirect: {}", fd),
                                span.clone(),
                            ));
                        }
                        _ => {
                            return Err(RuntimeError::VariableNotFound(
                                "Unsupported file descriptor for redirect".to_string(),
                                span.clone(),
                            ));
                        }
                    }
                }

                
                let status = cmd.status().unwrap_or(ExitStatus::from_raw(1));

                
                Ok(Value::Number(status.code().unwrap_or(-1) as f64))
            }

            Expr::CommandSubstitution(cmd_str, span) => {
                
                let output = std::process::Command::new("sh")
                    .arg("-c")
                    .arg(cmd_str)
                    .output()
                    .map_err(|e| RuntimeError::ExecutionFailed(e.to_string(), span.clone()))?;

                if !output.status.success() {
                    return Err(RuntimeError::VariableNotFound(
                        format!("Command substitution failed: {:?}", output.status),
                        span.clone(),
                    ));
                }

                let stdout = String::from_utf8(output.stdout)
                    .map_err(|e| RuntimeError::ExecutionFailed(e.to_string(), span.clone()))?;

                Ok(Value::Str(stdout.trim_end().to_string()))
            }
            Expr::Lambda { params, body, .. } => {
                let func = FunctionValue::UserDefined {
                    params,
                    body,
                    env: self.env.clone(),
                    is_async: false,
                    
                };
                Ok(Value::Function(Arc::from(func)))
            } 
              
        }
    }

    fn eval_binary_op(
        &mut self,
        left: Value,
        op: BinOp,
        right: Value,
        span: Range<usize>,
    ) -> Result<Value, RuntimeError> {
        match op {
            BinOp::Add => match (left, right) {
                (Value::Number(l), Value::Number(r)) => Ok(Value::Number(l + r)),
                (Value::Str(l), Value::Str(r)) => Ok(Value::Str(l + &r)),
                _ => Err(RuntimeError::InvalidArgument(
                    "Invalid operands for +".to_string(),
                    span.clone(),
                )),
            },
            BinOp::Sub => match (left, right) {
                (Value::Number(l), Value::Number(r)) => Ok(Value::Number(l - r)),
                _ => Err(RuntimeError::InvalidArgument(
                    "Invalid operands for +".to_string(),
                    span.clone(),
                )),
            },
            BinOp::Mul => match (left, right) {
                (Value::Number(l), Value::Number(r)) => Ok(Value::Number(l * r)),
                _ => Err(RuntimeError::InvalidArgument(
                    "Invalid operands for *".to_string(),
                    span.clone(),
                )),
            },
            BinOp::Div => match (left, right) {
                (Value::Number(l), Value::Number(r)) => Ok(Value::Number(l / r)),
                _ => Err(RuntimeError::InvalidArgument(
                    "Invalid operands for *".to_string(),
                    span.clone(),
                )),
            },

            BinOp::Less => match (left, right) {
                (Value::Number(l), Value::Number(r)) => Ok(Value::Bool(l < r)),
                _ => Err(RuntimeError::InvalidArgument(
                    "Invalid operands for <".to_string(),
                    span.clone(),
                )),
            },

            BinOp::Greater => match (left, right) {
                (Value::Number(l), Value::Number(r)) => Ok(Value::Bool(l > r)),
                _ => Err(RuntimeError::InvalidArgument(
                    "Invalid operands for >".to_string(),
                    span.clone(),
                )),
            },

            BinOp::LessEqual => match (left, right) {
                (Value::Number(l), Value::Number(r)) => Ok(Value::Bool(l <= r)),
                _ => Err(RuntimeError::InvalidArgument(
                    "Invalid operands for <=".to_string(),
                    span.clone(),
                )),
            },

            BinOp::GreaterEqual => match (left, right) {
                (Value::Number(l), Value::Number(r)) => Ok(Value::Bool(l >= r)),
                _ => Err(RuntimeError::InvalidArgument(
                    "Invalid operands for >=".to_string(),
                    span.clone(),
                )),
            },

            BinOp::Equal => Ok(Value::Bool(left == right)),

            BinOp::NotEqual => Ok(Value::Bool(left != right)),
            BinOp::Assign => {
                {
                    self.env.lock().unwrap().assign(
                        left.to_string().as_str(),
                        right.clone(),
                        span.clone(),
                    )?;
                }
                
                Ok(Value::Bool(left != right))
            }

            
            x => Err(RuntimeError::InvalidArgument(
                format!("Invalid argument or unimplemented: {:?}", x),
                span.clone(),
            )),
            
        }
    }

    
    fn eval_unary_op(
        &self,
        op: UnOp,
        val: Value,
        span: Range<usize>,
    ) -> Result<Value, RuntimeError> {
        match op {
            UnOp::Negate => match val {
                Value::Number(n) => Ok(Value::Number(-n)),
                _ => Err(RuntimeError::InvalidArgument(
                    "Invalid operand for unary -".to_string(),
                    span.clone(),
                )),
            },
            UnOp::LogicalNot => match val {
                Value::Bool(b) => Ok(Value::Bool(!b)),
                _ => Err(RuntimeError::InvalidArgument(
                    "Invalid operand for logical not".to_string(),
                    span.clone(),
                )),
            },
            UnOp::BitwiseNot => match val {
                Value::Number(n) => Ok(Value::Number(!(n as i64) as f64)), 
                _ => Err(RuntimeError::InvalidArgument(
                    "Invalid operand for bitwise not".to_string(),
                    span.clone(),
                )),
            },
        }
    }
    fn eval_block(&mut self, stmts: Vec<Stmt>) -> Result<Value, RuntimeError> {
        let new_env = Arc::new(Mutex::new(Environment::new_enclosed(self.env.clone())));
        let mut inner = Interpreter { env: new_env,exports: self.exports.clone() };
        for stmt in stmts {
            match inner.execute(stmt.clone(), stmt.span_is())? {
                ExecControl::Return(val) => return Ok(val),
                ExecControl::None => (),
                
                
                
                ExecControl::Break => (),
                ExecControl::Continue => (),
            }
        }
        Ok(Value::Null)
    }
    fn process_command_substitution(
        &self,
        input: &str,
        span: Range<usize>,
    ) -> Result<String, RuntimeError> {
        let mut output = String::new();
        let mut chars = input.chars().peekable();
        while let Some(c) = chars.next() {
            if c == '$' && chars.peek() == Some(&'(') {
                
                chars.next();

                
                let mut cmd = String::new();
                let mut depth = 1;
                while let Some(ch) = chars.next() {
                    if ch == '(' {
                        depth += 1;
                    } else if ch == ')' {
                        depth -= 1;
                        if depth == 0 {
                            break;
                        }
                    }
                    cmd.push(ch);
                }

                #[cfg(target_os = "linux")]
                let shell = "bash";
                #[cfg(target_os = "windows")]
                let shell = "powershell";
                
                let output_cmd = std::process::Command::new(current_exe().unwrap())
                    .arg(&cmd)
                    .output()
                    .map_err(|e| RuntimeError::ExecutionFailed(e.to_string(), span.clone()))?;

                if !output_cmd.status.success() {
                    return Err(RuntimeError::ExecutionFailed(
                        format!("Command substitution failed: {:?}", output_cmd.status),
                        span.clone(),
                    ));
                }

                let cmd_stdout = String::from_utf8(output_cmd.stdout)
                    .map_err(|e| RuntimeError::ExecutionFailed(e.to_string(), span.clone()))?;
                output.push_str(&cmd_stdout.trim_end());
            } else {
                output.push(c);
            }
        }
        Ok(output)
    }

    
    fn call_function(
        &mut self,
        func_val: Value,
        args: Vec<Value>,
        span: Range<usize>,
    ) -> Result<Value, RuntimeError> {
        match func_val {
            Value::Function(f) => match &*f {
                FunctionValue::UserDefined {
                    params,
                    body,
                    env,
                    is_async,
                } => {
                    if args.len() != params.len() {
                        return Err(RuntimeError::InvalidArgument(
                            "Wrong number of arguments".into(),
                            span.clone(),
                        ));
                    }
                    let new_env = env.clone();
                    for (param, arg) in params.iter().zip(args.into_iter()) {
                        {
                            let define = new_env.lock().unwrap().define(param.clone(), arg);
                            match define {
                                Ok(_) => {Ok::<(),RuntimeError>(())}
                                Err(x) => {
                                    return Err(RuntimeError::ExecutionFailed(x.to_string(),span.clone()))
                                }
                            };
                        }
                    }
                    let mut new_interpreter = Interpreter { env: new_env,exports: self.exports.clone() };
                    if *is_async {
                        new_interpreter.eval_block((*body.clone()).to_owned())
                    } else {
                        new_interpreter.eval_block((*body.clone()).to_owned())
                    }
                }
                FunctionValue::Native { func, .. } => func(args, self.env.clone())
                    .map_err(|e| RuntimeError::ExecutionFailed(e.to_string(), span.clone())),
            },
            Value::NativeFunction(native_fn) => native_fn(args, self.env.clone()).map_err(|e| e),
            _ => Err(RuntimeError::ExecutionFailed(
                "Attempt to call a non-function value".to_string(),
                span.clone(),
            )),
        }
    }
    
    fn eval_member_access(
        &self,
        obj_val: Value,
        property: String,
        span: Range<usize>,
    ) -> Result<Value, RuntimeError> {
        match obj_val {
            Value::Object(map_rc) => {
                let map = {
                    let x = map_rc.lock().unwrap();
                    x.clone()
                };
                map.get(&property).cloned().ok_or_else(|| {
                    RuntimeError::VariableNotFound(
                        format!("Property '{}' not found", property),
                        span.clone(),
                    )
                })
            }
            _ => Err(RuntimeError::ExecutionFailed(
                "Member access on non-object value".to_string(),
                span.clone(),
            )),
        }
    }


    fn run_command(
        &mut self,
        program: &str,
        args: &[String],
        redirects: &[Redirect],
        span: Range<usize>,
    ) -> Result<i32, RuntimeError> {
        use std::{
            collections::HashMap,
            ops::Range,
            process::{Command, Stdio},
        };

        #[cfg(unix)]
    use std::os::unix::process::ExitStatusExt;
        use std::borrow::Cow;
        #[cfg(target_os = "linux")]
        let mut cmd = {
            let mut c = Command::new("bash");
            let cmdline = std::iter::once(program)
                .chain(args.iter().map(|s| s.as_str()))
                .map(|s| shell_escape::escape(Cow::from(s)))
                .fold(String::new(), |mut acc, s| {
                    if !acc.is_empty() {
                        acc.push(' ');
                    }
                    acc.push_str(&s);
                    acc
                });
            c.args(&["-c", &cmdline]);
            c
        };

        #[cfg(target_os = "windows")]
        let mut cmd = {
            let mut c = Command::new("powershell");
            let cmdline = std::iter::once(program)
                .chain(args.iter().map(|s| s.as_str()))
                .fold(String::new(), |mut acc, s| {
                    if !acc.is_empty() {
                        acc.push(' ');
                    }
                    acc.push_str(s); 
                    acc
                });
            c.args(&["-Command", &format!("{}; exit $LASTEXITCODE", cmdline)]);
            c
        };

        
        for redirect in redirects {
            let filename_val = self.eval(redirect.clone().target, span.clone())?;
            let filename = filename_val.to_string_value(span.clone())?;

            let file = match redirect.kind {
                RedirectKind::Input => std::fs::File::open(&filename),
                RedirectKind::Output => std::fs::File::create(&filename),
                RedirectKind::OutputAppend => std::fs::OpenOptions::new()
                    .append(true)
                    .create(true)
                    .open(&filename),
            }
                .map_err(|e| RuntimeError::ExecutionFailed(e.to_string(), span.clone()))?;

            let stdio = Stdio::from(file);

            match redirect.fd {
                Some(0) | None if matches!(redirect.kind, RedirectKind::Input) => {
                    cmd.stdin(stdio);
                }
                Some(1) | None if matches!(redirect.kind, RedirectKind::Output | RedirectKind::OutputAppend) => {
                    cmd.stdout(stdio);
                }
                Some(2) => {
                    cmd.stderr(stdio);
                }
                Some(fd) => {
                    return Err(RuntimeError::ExecutionFailed(
                        format!("Unsupported file descriptor for redirect: {}", fd),
                        span.clone(),
                    ));
                }
                _ => {
                    return Err(RuntimeError::ExecutionFailed(
                        "Unsupported file descriptor for redirect".to_string(),
                        span.clone(),
                    ));
                }
            }
        }

        let mut child = cmd.spawn()
            .map_err(|e| RuntimeError::ExecutionFailed(e.to_string(), span.clone()))?;

        let status = child.wait()
            .map_err(|e| RuntimeError::ExecutionFailed(e.to_string(), span.clone()))?;

        #[cfg(unix)]
        {
            if let Some(code) = status.code() {
                Ok(code)
            } else if let Some(signal) = status.signal() {
                if signal == 2 {
                    return Err(RuntimeError::ExecutionFailed("Process interrupted by Ctrl+C".to_string(), span.clone()));
                } else {
                    return Err(RuntimeError::ExecutionFailed(format!("Process terminated by signal {}", signal), span.clone()));
                }
            } else {
                Ok(-1)
            }
        }

        #[cfg(windows)]
        {
            if let Some(code) = status.code() {
                if code == -1073741510 {
                    
                    return Err(RuntimeError::ExecutionFailed("Process interrupted by Ctrl+C".to_string(), span.clone()));
                } else {
                    return Ok(code);
                }
            } else {
                Ok(-1)
            }
        }
    }

    fn get_exports(&self) -> HashMap<String, Value> {
        self.clone().exports
    }
}

fn match_pattern(pattern: &PatternParser, value: &Value, env: &mut Environment) -> bool {
    match (pattern, value) {
        (PatternParser::Wildcard, _) => true,

        (PatternParser::Ident(name), val) => {
            let define = env.define(name.clone(), val.clone());

            true
        }

        (PatternParser::Number(n), Value::Number(v)) => n == v,

        (PatternParser::Str(s), Value::Str(v)) => s == v,

        (PatternParser::Array(pats), Value::Array(vals_rc)) => {
            let vals = {
                let x = vals_rc.lock().unwrap();
                x.clone()
            };
            if pats.len() != vals.len() {
                return false;
            }
            for (pat, val) in pats.iter().zip(vals.iter()) {
                if !match_pattern(pat, val, env) {
                    return false;
                }
            }
            true
        }

        (PatternParser::Object(pat_props), Value::Object(val_props_rc)) => {
            let val_props = {
                let x = val_props_rc.lock().unwrap();
                x.clone()
            };
            for (key, pat_val) in pat_props {
                match val_props.get(key) {
                    Some(val) => {
                        if !match_pattern(pat_val, val, env) {
                            return false;
                        }
                    }
                    None => return false,
                }
            }
            true
        }

        _ => false,
    }
}


pub fn get_offset(tokens: Vec<Token>, span: usize) -> usize {
    let mut count = 0;
    let mut total = 0;
    for x in tokens {
        if count != span {
            total += x.get_len();
            count += 1;
        }
    }
    total
}

pub fn sandboxed_eval(code: &str, env: Option<Arc<Mutex<Environment>>>) -> Value {
    let mut val = Value::Null;
    let lexer = Lexer::new(code);
    let mut tokens: Vec<Token> = lexer.lexer.collect();
    tokens.push(Token::EOF);
    
    
    
    let stmts = match parser().parse(tokens.clone()) {
        Ok(ast) => ast,
        Err(er) => {
            for error in er {
                use ariadne::{Label, Report, ReportKind, Source};
                let mut colors = ColorGenerator::new();
                let span = error.span();
                let file = "inline";

                let expected: Vec<_> = error
                    .expected()
                    .map(|x| {
                        x.clone()
                            .unwrap_or(Token::Identifier("Nothing!".to_string()))
                            .to_string()
                    })
                    .collect();

                let found = match error.found() {
                    None => "Nothing!".to_string(),
                    Some(x) => x.to_string(),
                };

                let zx = get_offset(tokens.clone(), span.start);
                let zy = get_offset(tokens.clone(), span.end);

                let message = format!("Unexpected token: found `{}`", found);

                let expected_msg = format!("Expected one of: {}", expected.join(", "));

                Report::build(ReportKind::Error, (file, zx..zy))
                    .with_message(&message)
                    .with_label(
                        Label::new((file, zx..zy))
                            .with_message(&message)
                            .with_color(colors.next())
                    )
                    .with_label(
                        Label::new((file, zx..zy))
                            .with_message(&expected_msg)
                            .with_color(colors.next())
                    )
                    .with_note("Check your syntax. Perhaps you missed a semicolon or used the wrong keyword.")
                    .finish()
                    .print((file, Source::from(code)))
                    .unwrap();
            }
            return val;
        }
    };
    
    
    let mut interpreter = if env.is_some() {
        Interpreter { env: env.unwrap(),exports:HashMap::new() }
    } else {
        Interpreter::new()
    };
    

    let start = stmts
        .first()
        .unwrap_or(&Stmt::Ignore {
            span: Range::from(Spany { start: 0, end: 0 }),
        })
        .span_is()
        .start;
    let end = stmts
        .last()
        .unwrap_or(&Stmt::Ignore {
            span: Range::from(Spany { start: 0, end: 0 }),
        })
        .span_is()
        .end;

    
    
    
    match interpreter.interpret(stmts, Range::from(Spany { start, end })) {
        Ok(Some(value)) => match value {
            Value::Null => {
                return val;
            }
            _ => val = value,
        },
        Ok(None) => return val,
        Err(error) => {
            
            use ariadne::{Label, Report, ReportKind, Source};
            let mut colors = ColorGenerator::new();
            let span = error.span();
            let file = "inline";

            let found = error.to_string();

            let zx = get_offset(tokens.clone(), span.start);
            let zy = get_offset(tokens.clone(), span.end);

            let message = format!("`{}`", found);

            Report::build(ReportKind::Error, (file, zx..zy))
                .with_message(&message)
                .with_label(
                    Label::new((file, zx..zy))
                        .with_message(&message)
                        .with_color(colors.next()),
                )
                .with_note("Interpreter Level Error")
                .finish()
                .print((file, Source::from(code)))
                .unwrap();
        }
    }
    return val;
}

pub fn eval_and_return_interpreter(code: &str, env: Option<Arc<Mutex<Environment>>>) -> Interpreter {
    let mut interpreter = if env.is_some() {
        Interpreter { env: env.unwrap(),exports: HashMap::new() }
    } else {
        Interpreter::new()
    };
    let mut val = Value::Null;
    let lexer = Lexer::new(code);
    let mut tokens: Vec<Token> = lexer.lexer.collect();
    tokens.push(Token::EOF);
    
    
    
    let stmts = match parser().parse(tokens.clone()) {
        Ok(ast) => ast,
        Err(er) => {
            for error in er {
                use ariadne::{Label, Report, ReportKind, Source};
                let mut colors = ColorGenerator::new();
                let span = error.span();
                let file = "inline";

                let expected: Vec<_> = error
                    .expected()
                    .map(|x| {
                        x.clone()
                            .unwrap_or(Token::Identifier("Nothing!".to_string()))
                            .to_string()
                    })
                    .collect();

                let found = match error.found() {
                    None => "Nothing!".to_string(),
                    Some(x) => x.to_string(),
                };

                let zx = get_offset(tokens.clone(), span.start);
                let zy = get_offset(tokens.clone(), span.end);

                let message = format!("Unexpected token: found `{}`", found);

                let expected_msg = format!("Expected one of: {}", expected.join(", "));

                Report::build(ReportKind::Error, (file, zx..zy))
                    .with_message(&message)
                    .with_label(
                        Label::new((file, zx..zy))
                            .with_message(&message)
                            .with_color(colors.next())
                    )
                    .with_label(
                        Label::new((file, zx..zy))
                            .with_message(&expected_msg)
                            .with_color(colors.next())
                    )
                    .with_note("Check your syntax. Perhaps you missed a semicolon or used the wrong keyword.")
                    .finish()
                    .print((file, Source::from(code)))
                    .unwrap();
            }
            return interpreter;
        }
    };
    
    
    

    let start = stmts
        .first()
        .unwrap_or(&Stmt::Ignore {
            span: Range::from(Spany { start: 0, end: 0 }),
        })
        .span_is()
        .start;
    let end = stmts
        .last()
        .unwrap_or(&Stmt::Ignore {
            span: Range::from(Spany { start: 0, end: 0 }),
        })
        .span_is()
        .end;

    
    
    
    match interpreter.interpret(stmts, Range::from(Spany { start, end })) {
        Ok(Some(value)) => match value {
            Value::Null => {
                return interpreter;
            }
            _ => val = value,
        },
        Ok(None) => return interpreter,
        Err(error) => {
            
            use ariadne::{Label, Report, ReportKind, Source};
            let mut colors = ColorGenerator::new();
            let span = error.span();
            let file = "inline";

            let found = error.to_string();

            let zx = get_offset(tokens.clone(), span.start);
            let zy = get_offset(tokens.clone(), span.end);

            let message = format!("`{}`", found);

            Report::build(ReportKind::Error, (file, zx..zy))
                .with_message(&message)
                .with_label(
                    Label::new((file, zx..zy))
                        .with_message(&message)
                        .with_color(colors.next()),
                )
                .with_note("Interpreter Level Error")
                .finish()
                .print((file, Source::from(code)))
                .unwrap();
        }
    }
    return interpreter;
}
