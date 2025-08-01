#[cfg(unix)]
use std::os::unix::fs::MetadataExt;
use std::io::BufReader;
use std::io::BufRead;


use std::io::{Write};
use std::time::{UNIX_EPOCH};
use colored::{ColoredString, Colorize};
use glob::Pattern;
use humansize::{file_size_opts};
use rand::prelude::SliceRandom;
use rand::thread_rng;
use serde_json::json;
use colored::Color as Color_;
fn color_for_name() -> Color_ {
    let colors = [
        Color_::Red,
        Color_::Green,
        Color_::Yellow,
        Color_::Blue,
        Color_::Magenta,
        Color_::Cyan,
    ];
    let mut rng = thread_rng();
    *colors.choose(&mut rng).unwrap()
}
fn print_tree(path: &std::path::Path, depth: usize, prefix: String, rainbow_mode:&bool, sort_key:&str, filter_pattern:Option<Pattern>) -> Result<(), String> {
    let entries = std::fs::read_dir(path).map_err(|e| format!("Failed to read {}: {}", path.display(), e))?;

    let mut files = Vec::new();

    for entry in entries {
        let entry = entry.map_err(|e| format!("Error reading entry: {}", e))?;
        let metadata = entry.metadata().map_err(|e| format!("Error reading metadata: {}", e))?;
        let path = entry.path();
        let file_name = entry.file_name().into_string().unwrap_or_else(|_| "<invalid utf8>".to_string());

        let is_dir = metadata.is_dir();
        let size = if is_dir { 0 } else { metadata.len() };
        let modified = metadata.modified()
            .ok()
            .and_then(|mtime| mtime.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);

        files.push((file_name, is_dir, size, modified, path));
    }

    if let Some(pattern) = &filter_pattern {
        files.retain(|(name, _is_dir, _size, _mtime, _path)| {
            pattern.matches(name)
        });
    }
    

    files.sort_by(|a, b| {
        if a.1 != b.1 {
            b.1.cmp(&a.1) 
        } else {
            match sort_key {
                "size" => b.2.cmp(&a.2), 
                "age"  => b.3.cmp(&a.3), 
                _      => a.0.to_lowercase().cmp(&b.0.to_lowercase()),
            }
        }
    });

    for (name, is_dir, size, modified, child_path) in files {
        let icon = if is_dir { "📁".blue() } else { "📄".normal() };
        let size_str = if is_dir {
            "".to_string()
        } else {
            size.file_size(file_size_opts::DECIMAL).unwrap_or("-".to_string())
        };
        let mtime_str = format!("{} ago", time_ago(modified));

        println!(
            "{}{} {:<15} {:^10} {:^10}",
            prefix,
            icon,
            if *rainbow_mode {
                name.color(color_for_name()).bold()
            } else if is_dir {
                name.blue().bold()
            } else {
                name.bright_green().bold()
            }
            ,
            size_str.dimmed()
                .bold()
                .bright_red()
            ,
            mtime_str.dimmed()
                .bold()
                .bright_green()
        );

        if is_dir {
            print_tree(&child_path, depth + 1, format!("{}  ", prefix),rainbow_mode, sort_key,filter_pattern.clone())?;
        }
    }

    Ok(())
}

fn file_icon(name: &str, is_dir: bool) -> ColoredString {
    if is_dir {
        return "📁".blue();
    }
    let lower = name.to_lowercase();
    if lower.ends_with(".rs") {
        "🦀".red()
    } else if lower.ends_with(".py") {
        "🐍".yellow()
    } else if lower.ends_with(".txt") || lower.ends_with(".md") {
        "📝".normal()
    } else if lower.ends_with(".zip") || lower.ends_with(".tar") || lower.ends_with(".gz") {
        "🗄".purple()
    } else if lower.ends_with(".mp3") || lower.ends_with(".wav") {
        "🎵".magenta()
    } else if lower.ends_with(".mp4") || lower.ends_with(".mkv") {
        "🎬".cyan()
    } else if lower.ends_with(".html") || lower.ends_with(".css") || lower.ends_with(".js") {
        "🌐".green()
    } else {
        "📄".normal()
    }
}

pub fn ls_command(args: Vec<String>) -> Result<(), String> {
    use glob::Pattern;
    if args.contains(&"--help".to_string()) {
        println!(
            "\
ls - a modern ls alternative
Usage:
  myll [OPTIONS]

Options:
  --tree             Show recursive tree view
  --rainbow          Color each file uniquely
  --sort [name|size|age]
                     Sort by name (default), size, or modified time
  --filter=PATTERN   Glob filter like '*.rs'
  --only-dirs        Show only directories
  --only-files       Show only files
  --json             Output in JSON format
  --du               Show total size summary
  --extensions       Show summary by file type
  --watch            Auto-refresh every 2 seconds
  --interactive      Enter the command with interactive mode
  --help             Show this help message
"
        );
        return Ok(());
    }

    let interactive_mode = args.iter().any(|a| a == "--interactive");
    if interactive_mode {
        let _ = ls_command_interactive();
        return Ok(());
    };
    let watch_mode = args.iter().any(|a| a == "--watch");
    let header_mode = args.iter().any(|a| a == "--header");
    let du_mode = args.iter().any(|a| a == "--du");
    let ext_mode = args.iter().any(|a| a == "--extensions");
    let only_dirs = args.iter().any(|a| a == "--only-dirs");
    let only_files = args.iter().any(|a| a == "--only-files");
    let json_mode = args.iter().any(|a| a == "--json");
    let mut filter_pattern: Option<Pattern> = None;

    let mut sort_key = "name".to_string();
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        if arg == "--sort" {
            if let Some(val) = iter.next() {
                let mut val_ = val.clone();
                val_.remove(0);
                sort_key = val_.clone();
            }
        }else if arg == "--filter" {
            if let Some(val) = iter.next() {
                let mut val_ = val.clone();
                val_.remove(0);
                val_.remove(0);
                val_.pop();
                filter_pattern = Some(Pattern::new(&val_)
                    .map_err(|e| format!("Invalid pattern '{}': {}", val, e))?);
            }
        }
    }
    let rainbow_mode = args.iter().any(|a| a == "--rainbow");
    let tree_mode = args.iter().any(|a| a == "--tree");
    let path = args.iter().find(|a| !a.starts_with('-') && !a.starts_with('=')).map(|s| s.as_str()).unwrap_or(".");
    
    
    loop {
        let entries = fs::read_dir(path).map_err(|e| format!("Error reading dir: {}", e))?;

        let mut files: Vec<(String, bool, i64, i64, String)> = Vec::new();
        if let Some(pattern) = &filter_pattern {
            files.retain(|(name, _is_dir, _size, _mtime, _path)| {
                pattern.matches(name)
            });
        }
        for entry in entries {
            let entry = entry.map_err(|e| format!("Error reading entry: {}", e))?;
            let metadata = entry.metadata().map_err(|e| format!("Error reading metadata: {}", e))?;
            let path = entry.path();
            let file_name = entry.file_name().into_string().unwrap_or_else(|_| "<invalid utf8>".to_string());

            let is_dir = metadata.is_dir();
            let size = if is_dir { 0 } else { metadata.len() };

            let modified = metadata.modified()
                .ok()
                .and_then(|mtime| mtime.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_secs())
                .unwrap_or(0);

            files.push((file_name, is_dir.clone(), size.clone() as i64, modified.clone() as i64, path.clone().to_str().unwrap().to_string()));
        }

        if only_dirs {
            files.retain(|(_, is_dir, _, _, _)| *is_dir);
        }
        if only_files {
            files.retain(|(_, is_dir, _, _, _)| !*is_dir);
        }

        if let Some(pattern) = &filter_pattern {
            files.retain(|(name, _is_dir, _size, _mtime, _path)| {
                pattern.matches(name)
            });
        }
        
        files.sort_by(|a, b| {
            if a.1 != b.1 {
                b.1.cmp(&a.1) 
            } else {
                match sort_key.as_str() {
                    "size" => b.2.cmp(&a.2), 
                    "age" => b.3.cmp(&a.3), 
                    _ => a.0.to_lowercase().cmp(&b.0.to_lowercase()),
                }
            }
        });


        let mut total_size: u64 = 0;
        let mut ext_counts: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
        use std::io::Write;

        print!("\x1B[2J\x1B[1;1H"); 
        std::io::stdout().flush().unwrap();
        if watch_mode {
            println!("{}", "Watching... (updates every 2s)".on_bright_green().black().bold());
        }
        if header_mode {
            println!(
                "{}{} {:^20} {:^10} {:^10}",
                "e".on_bright_purple().bright_white().bold(),
                "x".on_bright_purple().bright_white().bold(),
                "Name".on_bright_purple().bright_white().bold(),
                "Size".on_bright_purple().bright_white().bold(),
                "Age".on_bright_purple().bright_white().bold(),
            );
        }
        for (name, is_dir, size, _mtime, _path) in &files {
            if !is_dir {
                total_size += size.clone() as u64;

                let ext = Path::new(name).extension()
                    .and_then(|s| s.to_str())
                    .unwrap_or("(no ext)")
                    .to_string();
                *ext_counts.entry(ext).or_insert(0) += 1;
            }
        }


        

        for (name, is_dir, size, modified, _p) in &files {
            let icon = file_icon(&name, *is_dir);

            let size_str = if *is_dir {
                "".to_string()
            } else {
                use humansize::{file_size_opts as options};
                size.file_size(options::DECIMAL).unwrap_or("-".to_string())
            };
            let mtime_str = format!("{}s ago", time_ago(*modified as u64));

            if json_mode {
                let json_files: Vec<_> = files.iter().map(|(name, is_dir, size, mtime, _path)| {
                    json!({
    "name": name,
    "type": if *is_dir { "dir" } else { "file" },
    "size": size,
    "size_human": if *is_dir { "".to_string() } else {
                        size.file_size(file_size_opts::DECIMAL).unwrap_or("-".to_string())
                    },
    "modified": mtime,
    "mtime_ago": time_ago(*mtime as u64)
})
                }).collect();

                println!("{}", serde_json::to_string_pretty(&json_files).unwrap());
                return Ok(());
            } else if tree_mode {
                print_tree(std::path::Path::new(path), 0, "".to_string(), &rainbow_mode, sort_key.as_str(), filter_pattern)?;
                return Ok(());
            } else {
                println!(
                    "{} {:<15} {:^10} {:^10}",
                    icon,
                    if rainbow_mode {
                        name.on_color(color_for_name()).on_bright_white()
                    } else if *is_dir { name.blue().bold() } else { name.yellow().bold() },
                    size_str.dimmed()
                        .bold()
                        .bright_red()
                    ,
                    mtime_str.dimmed()
                        .bold()
                        .bright_green()
                );
            }
        }
        if du_mode {
            println!(
                "{}",
                format!("Total size: {}", total_size.file_size(file_size_opts::DECIMAL).unwrap_or("-".to_string()))
                    .on_bright_white()
                    .bold()
                    .black()
            );
        }

        if ext_mode {
            println!("{}", "Extensions summary:".on_magenta().bold().bright_white());
            for (ext, count) in ext_counts.iter() {
                print!(
                    "{}",
                    format!("  {}: {} file{}  ", format!(" {} ", ext).on_blue().bright_white(), count, if *count != 1 { "s" } else { "" })
                        .on_bright_yellow()
                        .black()
                );
            }
            println!("");
        }

        if !watch_mode {
            break;
        }

        std::thread::sleep(std::time::Duration::from_secs(2));
    }

    Ok(())
}
fn time_ago(secs: u64) -> String {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs();
    let diff = now.saturating_sub(secs);
    if diff < 60 {
        format!("{}s", diff)
    } else if diff < 3600 {
        format!("{}m", diff / 60)
    } else if diff < 86400 {
        format!("{}h", diff / 3600)
    } else {
        format!("{}d", diff / 86400)
    }
}

use std::{io, time::{Duration, SystemTime}, fs, path::{Path}, collections::HashMap};
use std::env::current_dir;
use std::fs::File;


use crossterm::{
    event::{self, Event, KeyCode},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{
    backend::CrosstermBackend,
    layout::{Constraint, Direction, Layout},
    style::{Color, Modifier, Style},
    widgets::{Block, Borders, List, ListItem, Paragraph},
    Terminal,
};
use humansize::{FileSize, file_size_opts as options};
use chrono::{DateTime, Local};
use crossterm::event::KeyEventKind;
use ratatui::prelude::Alignment;

pub fn ls_command_interactive() -> Result<(), io::Error> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let mut current_path = current_dir().unwrap();
    let mut sort_mode = "name";
    let mut only_dirs = false;
    let mut only_files = false;
    let mut selected_index: usize = 0;

    let mut show_hidden = false;
    let mut human_readable = true;
    let mut reverse_sort = false;
    let mut follow_symlinks = false;

    let mut preview_mode = false;
    let mut preview_content: Vec<String> = Vec::new();

    let mut grep_mode = false;
    let mut grep_query = String::new();
    let mut grep_results: Option<Vec<(String, bool, u64, i64, String, String)>> = None;

    let mut filter_input = String::new();
    let mut is_filter_mode = false;

    loop {
        let mut files = if let Some(ref results) = grep_results {
            results.clone()
        } else {
            read_directory(current_path.to_str().unwrap(), only_dirs, only_files, show_hidden, follow_symlinks)
        };

        if !filter_input.is_empty() {
            files = files.into_iter()
                .filter(|(name, _, _, _, _, _)| name.contains(&filter_input))
                .collect();
        }

        apply_sort(&mut files, sort_mode, reverse_sort);
        let (total_size, ext_counts) = compute_summary(&files);

        if selected_index >= files.len() && !files.is_empty() {
            selected_index = files.len() - 1;
        }

        let list_items: Vec<ListItem> = files.iter()
            .map(|(name, is_dir, size, mtime, perm, _)| {
                let icon = if *is_dir {"📁"} else {"📝"};
                let size_str = if *is_dir {"".to_string()} else { size.file_size(options::DECIMAL).unwrap_or("-".to_string()) };
                let mtime_str = format_time_ago(*mtime);
                ListItem::new(format!("{:<2} {:<20} {:>10} {:>10} {}", icon, name, size_str, mtime_str, perm))
            })
            .collect();

        let mut list_state = ratatui::widgets::ListState::default();
        if !files.is_empty() {
            list_state.select(Some(selected_index));
        }

        let selected_file_info = if let Some(selected) = files.get(selected_index) {
            let (name, is_dir, size, mtime, _, _) = selected;
            format!(
                "  Name: {}\n  Type: {}\n  Size: {}\n  Modified: {}",
                name,
                if *is_dir {"Directory"} else {"File"},
                if *is_dir {"-".to_string()} else { size.file_size(options::DECIMAL).unwrap_or("-".to_string()) },
                DateTime::<Local>::from(SystemTime::UNIX_EPOCH + Duration::from_secs(*mtime as u64))
            )
        } else {
            "No selection".to_string()
        };

        let total_space = fs2::total_space(current_path.clone())?;
        let free_space = fs2::free_space(current_path.clone())?;
        let remaining_space = total_space.checked_sub(free_space).unwrap_or(0);

        terminal.draw(|f| {
            let size = f.area();
            let chunks = Layout::default()
                .direction(Direction::Vertical)
                .constraints(
                    if is_filter_mode || grep_mode {
                        vec![Constraint::Length(3), Constraint::Percentage(85), Constraint::Length(2)]
                    } else {
                        vec![Constraint::Percentage(88), Constraint::Length(2)]
                    })
                .split(size);

            let list_chunks = Layout::default()
                .direction(Direction::Horizontal)
                .constraints([Constraint::Percentage(70), Constraint::Percentage(30)])
                .split(if is_filter_mode || grep_mode {chunks[1]} else {chunks[0]});

            let list = List::new(list_items)
                .block(Block::default()
                    .title(format!("{} (sort: {}, Dirs:{}, Files:{}, Filter:{})",
                                   current_path.display(),
                                   sort_mode, only_dirs, only_files,
                                   if filter_input.is_empty() {"off"} else {&filter_input}))
                    .borders(Borders::ALL))
                .highlight_style(Style::default()
                    .bg(Color::Blue)
                    .fg(Color::White)
                    .add_modifier(Modifier::BOLD))
                .highlight_symbol(">> ");

            let mut extensions = ext_counts.iter()
                .map(|(ext, cnt)| format!("  {}: {} file{}", ext, cnt, if *cnt != 1 {"s"} else {""}))
                .collect::<Vec<_>>();
            extensions.sort();
            let summary_text = format!(
                "Dir: {}\nTotal size: {}\nTotal disk size: {}\nDisk used: {}\nDisk free: {}\n\nExtensions:\n{}\n\nSelected:\n{}",
                current_path.display(),
                total_size.file_size(options::DECIMAL).unwrap_or("-".to_string()),
                total_space.file_size(options::DECIMAL).unwrap_or("-".to_string()),
                remaining_space.file_size(options::DECIMAL).unwrap_or("-".to_string()),
                free_space.file_size(options::DECIMAL).unwrap_or("-".to_string()),
                extensions.join("\n"),
                selected_file_info
            );

            let text = if preview_mode { preview_content.join("\n") } else { summary_text };
            let summary = Paragraph::new(text)
                .block(Block::default().title("Summary").borders(Borders::ALL))
                .style(Style::default().bg(Color::LightRed).fg(Color::LightBlue));

            f.render_stateful_widget(list, list_chunks[0], &mut list_state);
            f.render_widget(summary, list_chunks[1]);

            if grep_mode {
                let input = Paragraph::new(format!(":{}", grep_query))
                    .block(Block::default().borders(Borders::ALL).title("Grep content"));
                f.render_widget(input, chunks[0]);
            }

            if is_filter_mode {
                let input = Paragraph::new(format!("/:{}", filter_input))
                    .block(Block::default().borders(Borders::ALL).title("Filter"));
                f.render_widget(input, chunks[0]);
            }

            let help_text = "[↑↓]:Move  [Enter]:Open/Grep  [Backspace]:Up  [/]:Filter  [Esc]:Cancel  [s]:Sort  [d]:Dirs  [f]:Files  [a]:All  [q]:Quit\n  [h]:Hidden  [R]:Reverse  [l]:Links  [i]:Grep  [p]:Preview";
            let help = Paragraph::new(help_text)
                .style(Style::default().fg(Color::Yellow))
                .alignment(Alignment::Center);
            f.render_widget(help, chunks.last().unwrap().clone());
        })?;

        if event::poll(Duration::from_millis(50))? {
            if let Event::Key(key) = event::read()? {
                if key.kind == KeyEventKind::Press {
                    match key.code {
                        KeyCode::Esc => {
                            if is_filter_mode {
                                filter_input.clear();
                                is_filter_mode = false;
                            } else if grep_mode {
                                grep_query.clear();
                                grep_mode = false;
                            } else {
                                grep_results = None;
                            }
                        }
                        KeyCode::Enter => {
                            if grep_mode {
                                grep_mode = false;
                                let results = read_directory(current_path.to_str().unwrap(), only_dirs, only_files, show_hidden, follow_symlinks)
                                    .into_iter()
                                    .filter(|(name, is_dir, _, _, _, _)| {
                                        if *is_dir { return false; }
                                        let path = current_path.join(name);
                                        if let Ok(file) = fs::File::open(&path) {
                                            let reader = BufReader::new(file);
                                            for line in reader.lines().flatten() {
                                                if line.to_lowercase().contains(&grep_query.to_lowercase()) {
                                                    return true;
                                                }
                                            }
                                        }
                                        false
                                    })
                                    .collect();
                                grep_results = Some(results);
                                selected_index = 0;
                            } else if is_filter_mode {
                                is_filter_mode = false;
                            } else if let Some((name, is_dir, _, _, _, _)) = files.get(selected_index) {
                                if *is_dir {
                                    current_path.push(name);
                                    selected_index = 0;
                                    grep_results = None;
                                }
                            }
                        }
                        KeyCode::Char(c) => {
                            if is_filter_mode {
                                filter_input.push(c);
                            } else if grep_mode {
                                grep_query.push(c);
                            } else {
                                match c {
                                    'q' => break,
                                    'i' => { grep_mode = true; grep_query.clear(); }
                                    's' => sort_mode = match sort_mode { "name" => "size", "size" => "age", _ => "name" },
                                    'd' => { only_dirs = true; only_files = false; grep_results = None; }
                                    'f' => { only_files = true; only_dirs = false; grep_results = None; }
                                    'a' => { only_dirs = false; only_files = false; grep_results = None; }
                                    '/' => { is_filter_mode = true; filter_input.clear(); }
                                    'h' => show_hidden = !show_hidden,
                                    'H' => human_readable = !human_readable,
                                    'R' => reverse_sort = !reverse_sort,
                                    'l' => follow_symlinks = !follow_symlinks,
                                    'p' => preview_mode = !preview_mode,
                                    _ => {}
                                }
                            }
                        }
                        KeyCode::Backspace => {
                            if is_filter_mode {
                                filter_input.pop();
                            } else if grep_mode {
                                grep_query.pop();
                            } else if current_path.pop() {
                                selected_index = 0;
                                grep_results = None;
                            }
                        }
                        KeyCode::Up => {
                            if selected_index > 0 {
                                preview_content.clear();
                                selected_index -= 1;
                                if let Some((name, is_dir, _, _, _, _)) = files.get(selected_index) {
                                    if !*is_dir {
                                        let path = current_path.join(name);
                                        if let Ok(file) = File::open(&path) {
                                            let reader = BufReader::new(file);
                                            preview_content = reader.lines().take(30).filter_map(Result::ok).collect();
                                        }
                                    }
                                }
                            }
                        }
                        KeyCode::Down => {
                            if selected_index + 1 < files.len() {
                                preview_content.clear();
                                selected_index += 1;
                                if let Some((name, is_dir, _, _, _, _)) = files.get(selected_index) {
                                    if !*is_dir {
                                        
                                        let path = current_path.join(name);
                                        if let Ok(file) = File::open(&path) {
                                            let reader = BufReader::new(file);
                                            preview_content = reader.lines().take(30).filter_map(Result::ok).collect();
                                        }
                                    }
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
    }

    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    Ok(())
}


use rayon::prelude::*;

pub fn read_directory(
    path: &str,
    only_dirs: bool,
    only_files: bool,
    show_hidden: bool,
    follow_symlinks: bool,
) -> Vec<(String, bool, u64, i64, String, String)> {
    let entries = match fs::read_dir(path) {
        Ok(entries) => entries.collect::<Vec<_>>(),
        Err(_) => return vec![],
    };

    entries.par_iter()
        .filter_map(|entry| entry.as_ref().ok())
        .filter_map(|entry| {
            let path = entry.path();
            let metadata = if follow_symlinks {
                fs::metadata(&path).ok()?
            } else {
                fs::symlink_metadata(&path).ok()?
            };

            let is_dir = metadata.is_dir();
            if only_dirs && !is_dir { return None; }
            if only_files && is_dir { return None; }

            let size = if is_dir { 0 } else { metadata.len() };
            let mtime = metadata.modified()
                .ok()
                .and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok())
                .map(|d| d.as_secs() as i64)
                .unwrap_or(0);

            let name = path.file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("?")
                .to_string();
            if !show_hidden && name.starts_with('.') { return None; }

            let perm_str = {
                #[cfg(unix)]
                {
                    format!(
                        "{}{}{}{}{}{}{}{}{}",
                        if (metadata.mode() & 0o400) != 0 { "r" } else { "-" },
                        if (metadata.mode() & 0o200) != 0 { "w" } else { "-" },
                        if (metadata.mode() & 0o100) != 0 { "x" } else { "-" },
                        if (metadata.mode() & 0o040) != 0 { "r" } else { "-" },
                        if (metadata.mode() & 0o020) != 0 { "w" } else { "-" },
                        if (metadata.mode() & 0o010) != 0 { "x" } else { "-" },
                        if (metadata.mode() & 0o004) != 0 { "r" } else { "-" },
                        if (metadata.mode() & 0o002) != 0 { "w" } else { "-" },
                        if (metadata.mode() & 0o001) != 0 { "x" } else { "-" },
                    )
                }
                #[cfg(not(unix))]
                {
                    if metadata.permissions().readonly() { "r--".into() } else { "rw-".into() }
                }
            };

            let owner_group = {
                #[cfg(unix)]
                {
                    use users::{get_user_by_uid, get_group_by_gid};
                    let user = get_user_by_uid(metadata.uid())
                        .map(|u| u.name().to_string_lossy().to_string())
                        .unwrap_or("?".into());
                    let group = get_group_by_gid(metadata.gid())
                        .map(|g| g.name().to_string_lossy().to_string())
                        .unwrap_or("?".into());
                    format!("{}:{}", user, group)
                }
                #[cfg(not(unix))]
                {
                    "?".into()
                }
            };

            Some((name, is_dir, size, mtime, perm_str, owner_group))
        })
        .collect()
}

fn apply_sort(files: &mut Vec<(String,bool,u64,i64,String,String)>, mode: &str, reverse: bool) {
    match mode {
        "size" => files.sort_by(|a, b| b.2.cmp(&a.2)),
        "age"  => files.sort_by(|a, b| b.3.cmp(&a.3)),
        _      => files.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase())),
    }
    if reverse {
        files.reverse();
    }
}


fn compute_summary(files: &Vec<(String, bool, u64, i64, String, String)>) -> (u64, HashMap<String, usize>) {
    let mut total_size = 0;
    let mut ext_counts = HashMap::new();
    for (name, is_dir, size, _, _, _) in files {
        if !*is_dir {
            total_size += size;
            let ext = Path::new(name).extension()
                .and_then(|s| s.to_str())
                .unwrap_or("(no ext)").to_string();
            *ext_counts.entry(ext).or_insert(0) += 1;
        }
    }
    (total_size, ext_counts)
}

fn format_time_ago(epoch: i64) -> String {
    let datetime = DateTime::<Local>::from(SystemTime::UNIX_EPOCH + Duration::from_secs(epoch as u64));
    let now = Local::now();
    let duration = now.signed_duration_since(datetime);
    if duration.num_days() > 0 {
        format!("{}d ago", duration.num_days())
    } else if duration.num_hours() > 0 {
        format!("{}h ago", duration.num_hours())
    } else if duration.num_minutes() > 0 {
        format!("{}m ago", duration.num_minutes())
    } else {
        format!("{}s ago", duration.num_seconds())
    }
}
