use clap::{Parser};
use std::path::{Path, PathBuf};
use std::{env, fs, io};
use std::io::Write;
use std::fs::OpenOptions;
use walkdir::WalkDir;
use crossterm::event::{self, Event, KeyCode, KeyEventKind};
use ratatui::{Terminal};
use ratatui::prelude::{Alignment, Color, Constraint, Direction, Layout, Style};
use ratatui::widgets::{Block, Borders, List, ListItem, ListState, Wrap};
use ratatui::backend::CrosstermBackend;
use std::io::{BufRead, BufReader, stdout};

use fuzzy_matcher::skim::SkimMatcherV2;
use fuzzy_matcher::FuzzyMatcher;
use glob::glob;


#[derive(Parser, Debug)]
#[command(author, version, about)]
struct Args {
    
    path: String,

    
    #[arg(short, long)]
    strict: bool,

    
    #[arg(long)]
    interactive: bool,
}

const HISTORY_FILE: &str = ".mycd_history";
const HISTORY_MAX_LEN: usize = 50;

fn get_history_path() -> PathBuf {
    let home_dir = dirs::home_dir().expect("Cannot find home directory");
    home_dir.join(HISTORY_FILE)
}

use ratatui::{
    widgets::{Paragraph},
};

use crossterm::{execute};

fn count_dir_contents(path: &Path) -> (usize, usize, u64) {
    let mut num_dirs = 0;
    let mut num_files = 0;
    let mut total_size = 0;

    for entry in WalkDir::new(path).max_depth(1).into_iter().filter_map(Result::ok) {
        if entry.path() == path {
            continue;
        }
        if entry.file_type().is_dir() {
            num_dirs += 1;
        } else {
            num_files += 1;
            total_size += entry.metadata().map(|m| m.len()).unwrap_or(0);
        }
    }
    (num_dirs, num_files, total_size)
}

fn read_dirs(path: &Path) -> Vec<(PathBuf, usize, usize, u64)> {
    let mut dirs_info = vec![];
    if let Ok(entries) = fs::read_dir(path) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                let (dirs, files, size) = count_dir_contents(&path);
                dirs_info.push((path, dirs, files, size));
            }
        }
    }
    dirs_info
}

fn icd() -> io::Result<PathBuf> {
    enable_raw_mode()?;
    let mut stdout = stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let mut current_path = current_dir().unwrap();
    let mut dirs_info = read_dirs(&current_path);
    let mut selected_idx: usize = 0;
    let mut list_state = ListState::default();
    list_state.select(Some(selected_idx));

    let mut search_mode = false;
    let mut search_input = String::new();
    let mut filtered_dirs = dirs_info.clone();

    loop {
        terminal.draw(|f| {
            let size = f.area();

            let vertical_layout = Layout::default()
                .direction(Direction::Vertical)
                .constraints(
                    if search_mode {
                        vec![Constraint::Length(3), Constraint::Min(1), Constraint::Length(2)]
                    } else {
                        vec![Constraint::Min(1), Constraint::Length(2)]
                    }
                )
                .split(size);

            let horizontal_layout = Layout::default()
                .direction(Direction::Horizontal)
                .constraints([Constraint::Percentage(65), Constraint::Percentage(35)])
                .split(if search_mode { vertical_layout[1] } else { vertical_layout[0] });

            
            if search_mode {
                let input = Paragraph::new(search_input.clone())
                    .block(Block::default().title("Fuzzy Search").borders(Borders::ALL).border_style(Style::new().fg(Color::White)));
                f.render_widget(input, vertical_layout[0]);
            }

            let dirs_to_display = if search_mode {
                &filtered_dirs
            } else {
                &dirs_info
            };

            let items: Vec<ListItem> = dirs_to_display.iter()
                .map(|(path, dirs, files, size)| {
                    let name = path.file_name().unwrap_or_default().to_string_lossy();
                    ListItem::new(format!("{:<20} {:>3} dirs {:>3} files {:>10}",
                                          name,
                                          dirs,
                                          files,
                                          size.file_size(file_size_opts::DECIMAL).unwrap_or("-".to_string())))
                })
                .collect();

            let mut local_state = list_state.clone();
            local_state.select(Some(selected_idx));

            let list = List::new(items)
                .block(Block::default()
                    .title(format!("Current dir: {}", current_path.display()))
                    .borders(Borders::ALL).border_style(Style::new().fg(Color::LightCyan)))
                .highlight_style(Style::default().bg(Color::Blue).fg(Color::White))
                .highlight_symbol(">> ");

            f.render_stateful_widget(list, horizontal_layout[0], &mut local_state);

            
            let preview_text = if let Some((path, dirs, files, size)) = dirs_to_display.get(selected_idx) {
                let contents = fs::read_dir(path)
                    .map(|entries| {
                        entries
                            .flatten()
                            .filter_map(|e| {
                                let fname = e.file_name().to_string_lossy().to_string();
                                if e.path().is_dir() {
                                    Some(format!("  📁 {}", fname))
                                } else {
                                    Some(format!("  📝 {}", fname))
                                }
                            })
                            .collect::<Vec<_>>()
                            .join("\n")
                    })
                    .unwrap_or_else(|_| "  (cannot read contents)".to_string());

                format!(
                    "📁 {}\n\n📂 Subdirs: {}\n📄 Files: {}\n💾 Size: {}\n\nContents:\n{}\n\n📍 Path:\n{}",
                    path.file_name().unwrap_or_default().to_string_lossy(),
                    dirs,
                    files,
                    size.file_size(file_size_opts::DECIMAL).unwrap_or("-".to_string()),
                    contents,
                    path.display()
                )
            } else {
                "No selection".to_string()
            };

            let preview = Paragraph::new(preview_text)
                .block(Block::default().title("Preview").borders(Borders::ALL).border_style(Style::new().fg(Color::LightCyan)))
                .wrap(Wrap { trim: true });

            f.render_widget(preview, horizontal_layout[1]);

            
            let help = Paragraph::new("↑↓: move  ↵: enter dir  ⌫: up dir  s: search  esc: cancel search  q: quit")
                .style(Style::default().fg(Color::Yellow))
                .alignment(Alignment::Center);

            f.render_widget(help, *vertical_layout.last().unwrap());
        })?;

        
        if event::poll(std::time::Duration::from_millis(100))? {
            if let Event::Key(key) = event::read()? {
                if search_mode {
                    if key.kind == KeyEventKind::Press {
                        match key.code {
                            KeyCode::Esc => {
                                search_mode = false;
                                search_input.clear();
                                filtered_dirs = dirs_info.clone();
                                selected_idx = 0;
                            }
                            KeyCode::Char(c) => {
                                search_input.push(c);
                                filtered_dirs = dirs_info.iter()
                                    .filter(|(p, _, _, _)| {
                                        p.file_name()
                                            .unwrap_or_default()
                                            .to_string_lossy()
                                            .to_lowercase()
                                            .contains(&search_input.to_lowercase())
                                    })
                                    .cloned()
                                    .collect();
                                selected_idx = 0;
                            }
                            KeyCode::Enter => {
                                if let Some((path, _, _, _)) = filtered_dirs.get(selected_idx) {
                                    current_path = path.clone();
                                    dirs_info = read_dirs(&current_path);
                                    filtered_dirs = dirs_info.clone();
                                    selected_idx = 0;
                                    search_mode = false;
                                    search_input.clear();
                                }
                            }
                            KeyCode::Backspace => {
                                search_input.pop();
                                filtered_dirs = dirs_info.iter()
                                    .filter(|(p, _, _, _)| {
                                        p.file_name()
                                            .unwrap_or_default()
                                            .to_string_lossy()
                                            .to_lowercase()
                                            .contains(&search_input.to_lowercase())
                                    })
                                    .cloned()
                                    .collect();
                                selected_idx = 0;
                            }
                            _ => {}
                        }
                    }
                } else {
                    if key.kind == KeyEventKind::Press {
                        match key.code {
                            KeyCode::Char('s') => {
                                search_mode = true;
                                search_input.clear();
                            }
                            KeyCode::Up => {
                                if selected_idx > 0 {
                                    selected_idx -= 1;
                                }
                            }
                            KeyCode::Down => {
                                let len = if search_mode {
                                    filtered_dirs.len()
                                } else {
                                    dirs_info.len()
                                };
                                if selected_idx < len.saturating_sub(1) {
                                    selected_idx += 1;
                                }
                            }
                            KeyCode::Backspace => {
                                if current_path.pop() {
                                    dirs_info = read_dirs(&current_path);
                                    filtered_dirs = dirs_info.clone();
                                    selected_idx = 0;
                                }
                            }
                            KeyCode::Enter => {
                                if let Some((path, _, _, _)) = dirs_info.get(selected_idx) {
                                    current_path = path.clone();
                                    dirs_info = read_dirs(&current_path);
                                    filtered_dirs = dirs_info.clone();
                                    selected_idx = 0;
                                }
                            }
                            KeyCode::Char('q') => {
                                disable_raw_mode()?;
                                execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
                                terminal.show_cursor()?;
                                return Ok(current_path);
                            }
                            _ => {}
                        }
                    }
                }
            }
        }
    }
}

fn read_history() -> Vec<PathBuf> {
    let path = get_history_path();
    if !path.exists() {
        return Vec::new();
    }
    let file = std::fs::File::open(path).expect("Failed to open history file");
    let reader = BufReader::new(file);
    reader.lines()
        .filter_map(|l| l.ok())
        .map(|line| PathBuf::from(line))
        .collect()
}


fn add_to_history(dir: &PathBuf) {
    let mut history = read_history();

    
    history.retain(|p| p != dir);

    
    history.insert(0, dir.clone());

    
    if history.len() > HISTORY_MAX_LEN {
        history.truncate(HISTORY_MAX_LEN);
    }

    
    let path = get_history_path();
    let mut file = OpenOptions::new().write(true).create(true).truncate(true).open(path).expect("Failed to open history file for writing");
    for p in &history {
        writeln!(file, "{}", p.display()).expect("Failed to write to history file");
    }
}
fn find_glob_dirs(base: &PathBuf, pattern: &str) -> Vec<PathBuf> {
    let mut matches = Vec::new();
    
    let search_pattern = base.join(pattern).to_string_lossy().to_string();

    for entry in glob(&search_pattern).expect("Failed to read glob pattern") {
        if let Ok(path) = entry {
            if path.is_dir() {
                matches.push(path);
                if matches.len() >= 100 {
                    break;
                }
            }
        }
    }
    matches
}

fn split_path_segments(input: &str) -> Vec<&str> {
    input.split(|c| c == '/' || c == '\\').filter(|s| !s.is_empty()).collect()
}


fn partial_path_match(path: &Path, input_segments: &[&str], matcher: &SkimMatcherV2) -> bool {
    let path_segments: Vec<String> = path.iter()
        .map(|os_str| os_str.to_string_lossy().to_lowercase())
        .collect();

    let mut input_idx = 0;
    let mut path_idx = 0;

    while input_idx < input_segments.len() && path_idx < path_segments.len() {
        if let Some(score) = matcher.fuzzy_match(&path_segments[path_idx], &input_segments[input_idx].to_lowercase()) {
            if score > 0 {
                input_idx += 1;
            }
        }
        path_idx += 1;
    }

    input_idx == input_segments.len()
}

fn find_fuzzy_dirs(start: &PathBuf, target: &str) -> Vec<PathBuf> {
    let matcher = SkimMatcherV2::default();
    let mut matches = Vec::new();
    let input_segments = split_path_segments(target);

    for entry in WalkDir::new(start)
        .follow_links(true)
        .max_depth(5)
        .into_iter()
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_dir())
    {
        let path = entry.path();
        if partial_path_match(path, &input_segments, &matcher) {
            matches.push(path.to_path_buf());
            if matches.len() >= 100 {
                break;
            }
        }
    }
    matches
}

fn show_picker(options: &[PathBuf]) -> Option<PathBuf> {
    let mut selected_idx: usize = 0;
    let mut list_state = ListState::default();
    list_state.select(Some(selected_idx));

    let mut stdout = stdout();
    crossterm::terminal::enable_raw_mode().unwrap();
    let backend = CrosstermBackend::new(&mut stdout);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal.clear().unwrap();

    loop {
        terminal.draw(|f| {
            let items: Vec<ListItem> = options.iter()
                .map(|p| ListItem::new(p.to_string_lossy()))
                .collect();

            let list = List::new(items)
                .highlight_style(Style::default().bg(Color::Blue).fg(Color::White))
                .highlight_symbol(">> ");

            let chunks = Layout::default()
                .direction(Direction::Vertical)
                .constraints([Constraint::Percentage(100)].as_ref())
                .split(f.area());

            f.render_stateful_widget(list, chunks[0], &mut list_state);
        }).unwrap();

        if event::poll(std::time::Duration::from_millis(100)).unwrap() {
            if let Event::Key(key) = event::read().unwrap() {
                if key.kind == KeyEventKind::Press {
                    match key.code {
                        KeyCode::Down => {
                            if selected_idx < options.len() - 1 {
                                selected_idx += 1;
                                list_state.select(Some(selected_idx));
                            }
                        }
                        KeyCode::Up => {
                            if selected_idx > 0 {
                                selected_idx -= 1;
                                list_state.select(Some(selected_idx));
                            }
                        }
                        KeyCode::Enter => {
                            crossterm::terminal::disable_raw_mode().unwrap();
                            terminal.clear().unwrap();
                            return Some(options[selected_idx].clone());
                        }
                        KeyCode::Esc => {
                            crossterm::terminal::disable_raw_mode().unwrap();
                            terminal.clear().unwrap();
                            return None;
                        }
                        _ => {}
                    }
                }
            }
        }
    }
}
use std::collections::HashMap;
use std::env::{current_dir, set_current_dir};
use std::fs::File;


use crossterm::style::Stylize;
use crossterm::terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen};
use humansize::{file_size_opts, FileSize};
use crate::builtin::ls::ls_command;

fn get_bookmarks() -> HashMap<String, PathBuf> {
    let mut map = HashMap::new();

    let home = dirs::home_dir().expect("Cannot find home directory");
    let bookmarks_file = home.join(".directory_bookmarks");

    if bookmarks_file.exists() {
        if let Ok(file) = File::open(bookmarks_file) {
            let reader = BufReader::new(file);
            for line in reader.lines().flatten() {
                if let Some(pos) = line.find('=') {
                    let name = line[..pos].trim().to_string();
                    let path = line[pos+1..].trim();
                    
                    let path = if path.starts_with('~') {
                        let mut p = home.clone();
                        p.push(&path[1..]);
                        p
                    } else {
                        PathBuf::from(path)
                    };
                    map.insert(name, path);
                }
            }
        }
    }else {
        let file = fs::File::create_new(bookmarks_file);
        if file.is_err() {
            eprintln!("{}", "Failed to create bookmark_file.".red());
        }else {
            file.unwrap();
        }
    }
    map
}


fn find_parent_with_file(start: &Path, filename: &str) -> Option<PathBuf> {
    let mut current = start;

    loop {
        let candidate = current.join(filename);
        if candidate.exists() {
            return Some(current.to_path_buf());
        }
        match current.parent() {
            Some(parent) => current = parent,
            None => break,
        }
    }
    None
}

pub fn cd_command(args: Vec<String>) {
    let interactive_mode = args.get(0).is_none();
    if interactive_mode {
        match icd() {
            Ok(p) => {
                match set_current_dir(p) {
                    Ok(_) => {}
                    Err(e) => { eprintln!("{}", e) }
                };
                return;
            }
            Err(e) => {
                eprintln!("{}", e);
                return;
            }
        }
    }
    let mut target_path = args.iter().find(|a| !a.starts_with('-') && !a.starts_with('@') ).map(|s| s.as_str()).unwrap_or(".").to_string();
    
    let fuzzy = args.iter().any(|a| a == "-f");
    let ls = args.iter().any(|a| a == "--ls");
    let current_dir = env::current_dir().unwrap();

    let mut up_filename: Option<&str> = None;

    for i in 0..args.len() {
        if args[i] == "--up" && i + 1 < args.len() {
            up_filename = Some(args[i + 1].as_str());
            break;
        }
    }

    if let Some(filename) = up_filename {
        if let Some(target_dir) = find_parent_with_file(&current_dir, filename) {
            env::set_current_dir(&target_dir).expect("Failed to change directory");
            println!("{}", target_dir.display());
            return;
        } else {
            eprintln!("No parent directory containing file '{}' found.", filename);
            std::process::exit(1);
        }
    }

    let named_dir = match args.get(0).unwrap().as_str() {
        "--document" => { dirs::document_dir() }
        "--desktop" => { dirs::desktop_dir() }
        "--downloads" => { dirs::download_dir() }
        "--home" => { dirs::home_dir() }
        "--executable" => { dirs::executable_dir() }
        "--audio" => { dirs::audio_dir() }
        "--cache" => { dirs::cache_dir() }
        "--config" => { dirs::config_dir() }
        "--config_local" => { dirs::config_local_dir() }
        "--data" => { dirs::data_dir() }
        "--data_local" => { dirs::data_local_dir() }
        "--font" => { dirs::font_dir() }
        "--picture" => { dirs::picture_dir() }
        "--preference" => { dirs::preference_dir() }
        "--public" => { dirs::public_dir() }
        "--runtime" => { dirs::runtime_dir() }
        "--state" => { dirs::state_dir() }
        "--template" => { dirs::template_dir() }
        "--video" => { dirs::video_dir() }
        _ => { Some(PathBuf::from("___")) }
    };

    if let Some(target_path) = args.iter().find(|a| !a.starts_with('-')) {
        if target_path.starts_with('@') {
            let bookmarks = get_bookmarks();
            let key = &target_path[1..]; 
            if let Some(path) = bookmarks.get(key) {
                if path.exists() && path.is_dir() {
                    env::set_current_dir(path).expect("Failed to change directory");
                    
                    return;
                } else {
                    eprintln!("Bookmark '{}' points to invalid path: {}", key, path.display());
                    std::process::exit(1);
                }
            } else {
                eprintln!("Bookmark '{}' not found", key);
                std::process::exit(1);
            }
        }
    }

    if let Some(x) = named_dir.clone() {
        if x.to_str().unwrap() == "___" {
        } else {
            add_to_history(&current_dir);
            env::set_current_dir(&x).unwrap();
            return
        }
    }else{
        eprintln!("The specified path doesn't exist for this os.");
        std::process::exit(1);
    }
    
    let is_glob = args.iter().any(|a| a == "-g");
    
    
    
    if let Some(path) = args.get(0) {
        if path.starts_with('-') && path.len() > 1 {
            
            if let Ok(n) = path[1..].parse::<usize>() {
                let history = read_history();
                if n == 0 || n > history.len() {
                    eprintln!("No {}-th directory in history.", n);
                    std::process::exit(1);
                }
                let target = &history[n - 1];
                add_to_history(&current_dir);
                env::set_current_dir(target).unwrap();
                return;
            }
        }
    }

    if let Some(_) = args.iter().find(|a| *a == "-") {
        let history = read_history();
        if history.len() < 2 {
            eprintln!("No previous directory in history.");
            std::process::exit(1);
        }
        
        let target = &history[1];
        add_to_history(&current_dir);
        env::set_current_dir(target).unwrap();
        return;
    }
    if is_glob {
        target_path.remove(0);
        target_path.pop();
        let matches = find_glob_dirs(&current_dir, &target_path);

        if matches.is_empty() {
            eprintln!("No directories matching glob pattern '{}'", target_path);
            std::process::exit(1);
        } else if matches.len() == 1 {
            add_to_history(&current_dir);
            env::set_current_dir(&matches[0]).unwrap();
        } else {

                if let Some(selected) = show_picker(&matches) {
                    add_to_history(&current_dir);
                    env::set_current_dir(&selected).unwrap();
                } else {
                    eprintln!("Cancelled selection.");
                    std::process::exit(0);
                }
        }
        return;
    }

    if fuzzy {
        let matches = find_fuzzy_dirs(&current_dir, &target_path);

        if matches.is_empty() {
            eprintln!("No directories matching '{}'", target_path);
            std::process::exit(1);
        } else if matches.len() == 1 {
            add_to_history(&current_dir);
            env::set_current_dir(&matches[0]).unwrap();
        } else {
            
                if let Some(selected) = show_picker(&matches) {
                    add_to_history(&current_dir);
                    env::set_current_dir(&selected).unwrap();
                } else {
                    eprintln!("Cancelled selection.");
                    std::process::exit(0);
                }
            
                
                
                
            
        }
    } else {
        let path = current_dir.join(target_path);
        if path.exists() && path.is_dir() {
            add_to_history(&current_dir);
            env::set_current_dir(&path).expect("Failed to change directory");
        } else {
            eprintln!("The specified path doesn't exist. Please check syntax or use -f for fuzzy matching.");
            std::process::exit(1);
        }
    }
    if ls {
        let _ = ls_command(vec![]);
    }
}