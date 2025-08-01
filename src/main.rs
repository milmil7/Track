pub mod lexer;
pub mod parser;
pub mod type_;
pub mod environment;
pub mod interptreter;
pub mod builtin;

use crossterm::event::KeyEvent;
use crate::interptreter::sandboxed_eval;
use std::env::{args, current_dir};
use std::fs::File;
use std::sync::{Arc, Mutex};
lazy_static::lazy_static! {
    pub static ref HISTORY: Mutex<Vec<String>> = Mutex::new(Vec::new());
}

use reedline::{DefaultPrompt, Reedline, Signal, Completer, Prompt, PromptEditMode, Suggestion, Span, PromptHistorySearch, FileBackedHistory, Emacs, ReedlineEvent, KeyModifiers, KeyCode, default_emacs_keybindings, EditMode, DefaultCompleter, ColumnarMenu, ExampleHighlighter, ReedlineMenu, DefaultHinter, Vi, default_vi_insert_keybindings, default_vi_normal_keybindings, MenuBuilder};
use std::borrow::Cow;
use std::collections::HashSet;
use std::{env, fs};
use hostname::{get,};
use std::io;
use std::io::{BufRead, Stdin, Write};
use std::ops::Deref;
use std::path::PathBuf;
use colored::Colorize;
use crossterm::style::Stylize;
use nu_ansi_term::{Color, Style};

trait CustomEventHandler {
    fn handle_custom_event(&mut self, event: &str) -> anyhow::Result<()>;
}

impl CustomEventHandler for Reedline {
    fn handle_custom_event(&mut self, event: &str) -> anyhow::Result<()> {
        match event {
            "quit_special" => {
                println!("1234");
                Ok(())
            },
            "custom_action" => {
                Ok(())
            },
            _ => Err(Error::msg("Unknown custom event")),
        }
    }
}

struct MyCompleter {
    commands: HashSet<String>,
}

impl Completer for MyCompleter {
    fn complete(&mut self, line: &str, pos: usize) -> Vec<Suggestion> {
        let start = line[..pos].rfind(' ').map_or(0, |i| i + 1);
        let word = &line[start..pos].to_lowercase();

        self.commands.iter()
            .filter(|cmd| cmd.starts_with(word))
            .map(|cmd| Suggestion {
                value: cmd.clone(),
                description: None,
                style: None,
                extra: None,
                append_whitespace: true, 
                span: Span { start, end: pos },

            })
            .collect()
    }
}


struct MyPrompt {
    prompt_string: String,
}

impl MyPrompt {
    fn new() -> Self {
        Self {
            prompt_string: build_prompt(),
        }
    }
}

impl Prompt for MyPrompt {
    fn render_prompt_left(&self) -> Cow<str> {
        Cow::Borrowed(&self.prompt_string)
    }

    fn render_prompt_right(&self) -> Cow<str> {
        Cow::Borrowed("")
    }

    fn render_prompt_indicator(&self, _prompt_mode: PromptEditMode) -> Cow<str> {
        Cow::Borrowed("")
    }

    fn render_prompt_multiline_indicator(&self) -> Cow<str> {
        Cow::Borrowed("")
    }

    fn render_prompt_history_search_indicator(&self, _search: PromptHistorySearch) -> Cow<str> {
        
        Cow::Borrowed("[history search]")
    }
}

fn get_user() -> String {
    use whoami::username;
    #[cfg(target_os = "linux")]
    let user = users::get_current_username()
        .and_then(|os_str| os_str.into_string().ok())
        .unwrap_or_else(|| "user".to_string());
    #[cfg(target_os = "windows")]
    let user = whoami::username();
    user

}


pub fn get_host() -> Result<String, String> {
    Ok(get() 
        .map_err(|e| format!("Failed to get host: {}", e))?
        .to_str()
        .unwrap_or("Host").parse().unwrap())
}

pub fn get_cwd() -> Result<String, String> {
    Ok(env::current_dir()
        .map_err(|e| format!("Failed to get current directory: {}", e))?
        .display()
        .to_string())
}

fn build_prompt() -> String {
    let user = get_user();
    let host = get_host().unwrap();
    let cwd = get_cwd().unwrap();
    let length = user.len() + host.len();
    let line = "─".repeat(length);

    format!("{}{}{}{}{}─╮ {}\n╭─{}──╯\n╰─{} \x1b[0m","[".bright_blue().bold(), user.bright_green().bold(), "@".bright_blue().bold(), host.bright_red().bold(),"]".bright_blue().bold(), cwd.bright_cyan().bold(),line,"#".bright_green().bold())
}

use reedline::{EditCommand};
use arboard::Clipboard;


use once_cell::sync::Lazy;

pub static GLOBAL_ENV: Lazy<Arc<Mutex<Environment>>> = Lazy::new(|| {
    Arc::new(Mutex::new(Environment::new()))
});


fn load_command_files() -> io::Result<Vec<String>> {
    
    let mut dir_path = std::env::current_exe()?;
    dir_path.pop(); 
    dir_path.push("COMMANDS");
    
    
    if !dir_path.exists() {
        fs::create_dir_all(&dir_path)?;
    }

    let greet_file_path = dir_path.join("greet.track");
    if !greet_file_path.exists() {
        let mut file = File::create(&greet_file_path)?;
        writeln!(
            file,
            "COMMAND greet {{\n    print(\"Hello\" + name);\n}}"
        )?;
    }
    
    let mut contents = Vec::new();

    
    for entry in fs::read_dir(&dir_path)? {
        let entry = entry?;
        let path = entry.path();

        if path.is_file() {
            let content = fs::read_to_string(&path)?;
            contents.push(content);
        }
    }

    Ok(contents)
}


#[tokio::main]
async fn main() -> io::Result<()> {
    if args().len() > 1 {
        let cmd = args().next().unwrap();
        sandboxed_eval(&cmd, Some(GLOBAL_ENV.clone()));
        return Ok(());
    }

    println!(
    "{red_bg} {black_fg}  ▄▄      ▄▄   {reset}{white_fg}{bold} Hi!{black_fg}
{red_bg} {white_fg}▄▄{reset}{black_fg}██{reset}{white_fg}{red_bg}▄▄▄▄▄▄{black_fg}██{white_fg}▄▄ {reset}{white_fg}{bold} Welcome to {red_fg}Track Shell{reset}!{black_fg}
{red_bg}   ██      ██   {reset}{white_fg}{bold} Designed mostly for terminal experience.{black_fg}
{red_bg} {white_fg}▄▄{black_fg}██{white_fg}▄▄▄▄▄▄{black_fg}██{white_fg}▄▄ {reset}{white_fg}{bold} Github: {cyan_fg}https://github.com/milmil7/Track{reset}{black_fg}  
{red_bg}   ██      ██   {reset}{white_fg}{bold} Version {green_fg}0.1.0{black_fg}{reset}
{red_bg} {white_fg}▄▄{black_fg}██{white_fg}▄▄▄▄▄▄{black_fg}██{white_fg}▄▄ {reset}{white_fg}{bold} {yellow_fg}Please consider contributing{reset}{black_fg}
{red_bg}   ██      ██   {reset}{white_fg}{bold} Have Fun :){black_fg}
{reset}{red_fg}▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀{reset}{white_fg}{bold}{black_fg}",
    red_bg = "\x1b[41m",
    white_fg = "\x1b[37m",
    black_fg = "\x1b[30m",
    red_fg = "\x1b[31m",
    bold = "\x1b[1m",
    green_fg   = "\x1b[32m",
    cyan_fg    = "\x1b[36m",
    yellow_fg  = "\x1b[33m",
    reset = "\x1b[0m"
);

    extern crate ctrlc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;
    use std::time::Duration; 
    use std::thread; 
    let running = Arc::new(AtomicBool::new(true));
    let r = running.clone();
    thread::spawn(move || {
            match load_command_files() {
                Ok(files) => {
                    for (i, content) in files.iter().enumerate() {
                        sandboxed_eval(content, Some(GLOBAL_ENV.clone()));
                    }
                }
                Err(e) => eprintln!("Failed to load commands: {}", e),
            }
    });

    ctrlc::set_handler(move || {
        println!("\nCtrl-C received!");
        r.store(false, Ordering::SeqCst);
    }).expect("Error setting Ctrl-C handler");

    

    let builtins = vec![
        "true".to_string(), "false".to_string(), "print".to_string(), "len".to_string(), "input".to_string(), "open".to_string(), "close".to_string(),
        "write".to_string(), "read".to_string(), "toNumber".to_string(), "toString".to_string(), "abs".to_string(), "round".to_string(), "min".to_string(), "max".to_string(),
        "sum".to_string(), "sqrt".to_string(), "pow".to_string(), "sin".to_string(), "cos".to_string(), "tan".to_string(), "log".to_string(),
        "lower".to_string(), "upper".to_string(), "strip".to_string(), "split".to_string(), "join".to_string(), "replace".to_string(), "substr".to_string(), "charAt".to_string(),
        "append".to_string(), "pop".to_string(), "insert".to_string(), "remove".to_string(), "sort".to_string(), "reverse".to_string(), "index".to_string(),
        "slice".to_string(), "map".to_string(), "filter".to_string(), "reduce".to_string(), "drop".to_string(), "exit".to_string(),
        "getenv".to_string(), "time".to_string(), "sleep".to_string(), "get".to_string(), "json".to_string(), "nosj".to_string(), "http".to_string(),
        "echo".to_string(), "exit".to_string(), "cd".to_string(), "ls".to_string(), "icof".to_string(), "ping".to_string(), "netstat".to_string(), "don".to_string(),"pwd".to_string(),
        "mkdir".to_string(), "rmdir".to_string(), "grim".to_string(), "download".to_string(), "sis".to_string(), "rm".to_string(), "cp".to_string(), "mv".to_string(),
        "donkey".to_string(),"wipe".to_string(), "touch".to_string(), "envin".to_string(), "envout".to_string(), "envck".to_string(), "eval".to_string()
    ];

    let language_keywords = vec![
        "if".to_string(), "set".to_string(), "else".to_string(), "elif".to_string(), "try".to_string(), "catch".to_string(),
        "while".to_string(), "for".to_string(), "continue".to_string(), "break".to_string(), "return".to_string(),
        "let".to_string(), "const".to_string(), "switch".to_string(), "case".to_string(), "select".to_string(), "until".to_string(),
        "in".to_string(), "impo".to_string(), "expo".to_string(), "all".to_string(), "from".to_string(), "as".to_string(), "dflt".to_string(),
        "except".to_string(), "function".to_string()
    ];

    let mut commands = vec![];
    commands.extend(language_keywords.iter().cloned());
    commands.extend(get_path_commands().await);
    commands.extend(get_dir_items());
    commands.extend(builtins.iter().cloned());

    let completer = Box::new(DefaultCompleter::new_with_wordlen(commands.clone(), 1));
    let completion_menu = Box::new(ColumnarMenu::default().with_name("completion_menu"));

    let mut keybindings = default_vi_insert_keybindings();

    keybindings.add_binding(
        KeyModifiers::CONTROL | KeyModifiers::SHIFT,
        KeyCode::Char('c'),
        ReedlineEvent::Edit(vec![
            EditCommand::InsertString("COPY_PLACEHOLDER".to_string())
        ]),
    );
    keybindings.add_binding(
        KeyModifiers::CONTROL,
        KeyCode::Char('v'),
        ReedlineEvent::Edit(vec![EditCommand::PasteCutBufferAfter]),
    );


    keybindings.add_binding(
        KeyModifiers::NONE,
        KeyCode::Tab,
        ReedlineEvent::UntilFound(vec![
            ReedlineEvent::Menu("completion_menu".to_string()),
            ReedlineEvent::MenuNext,
        ]),
    );

    
    keybindings.add_binding(
        KeyModifiers::SHIFT,
        KeyCode::Enter,
        ReedlineEvent::Edit(vec![EditCommand::InsertNewline]),
    );

    let edit_mode = Box::new(Vi::new(
        default_vi_insert_keybindings(),
        default_vi_normal_keybindings(),
    ));
    let history = Box::new(
        FileBackedHistory::with_file(5, get_history_path())
            .expect("Error configuring history with file"),
    );

    let mut line_editor = Reedline::create()
        .with_completer(completer)
        .with_history(history)
        .with_menu(ReedlineMenu::EngineCompleter(completion_menu))
        .with_edit_mode(edit_mode)
        .with_hinter(Box::new(
            DefaultHinter::default()
        ))
        .with_highlighter(Box::new(ExampleHighlighter::new(commands)));

    let path_commands = get_path_commands().await;
    let mut dir_items = get_dir_items(); 

    let mut last_dir = std::env::current_dir().ok();
    

    loop {
        let current_dir = std::env::current_dir().ok();
        if current_dir != last_dir {
            last_dir = current_dir;
            dir_items = get_dir_items(); 
        }
        update_completions(
            &mut line_editor,
            &mut last_dir,
            &language_keywords,
            &builtins,
            &path_commands,
            &dir_items,
        );

        let prompt = MyPrompt::new();
        match line_editor.read_line(&prompt) {
            Ok(Signal::Success(line)) => {
                let line = line.trim();
                
                if line.is_empty() {
                    continue;
                }
                if line == "exit" || line == "quit" {
                    break;
                }

                let x = sandboxed_eval(line, Some(GLOBAL_ENV.clone()));
                if x.type_name() != "null" {
                    println!("{}", x);
                }
            }
            Ok(Signal::CtrlC) => {
                println!("^C");
                continue;
            }
            Ok(Signal::CtrlD) => {
                break;
            }
            Err(err) => {
                eprintln!("Error: {:?}", err);
                break;
            }
            _ => {break}
        }
    }

    println!("Goodbye!");
    Ok(())
}

async fn get_path_commands() -> Vec<String> {
    let mut cmds = Vec::new();
    if let Some(paths) = std::env::var_os("PATH") {
        for path in std::env::split_paths(&paths) {
            if let Ok(entries) = tokio::fs::read_dir(path).await {
                let mut entries = entries;
                while let Ok(Some(entry)) = entries.next_entry().await {
                    let path = entry.path();
                    if path.is_file() {
                        if let Some(file_name) = path.file_stem().and_then(|s| s.to_str()) {
                            cmds.push(file_name.to_string());
                        }
                    }
                }
            }
        }
    }
    cmds
}
fn get_dir_items() -> Vec<String> {
    let mut items = Vec::new();
    if let Ok(path) = current_dir() {
        if let Ok(entries) = fs::read_dir(path) {
            for entry in entries.flatten() {
                let path = entry.path();
                if let Some(file_name) = path.file_stem().and_then(|s| s.to_str()) {
                    items.push(file_name.to_string());
                }
            }
        }
    }
    items
}

use std::mem;
use anyhow::Error;
use copypasta::ClipboardProvider;
use crossterm::cursor::position;
use dirs::home_dir;
use crate::environment::Environment;

fn update_completions(
    line_editor: &mut Reedline,
    last_dir: &mut Option<PathBuf>,
    language_keywords: &[String],
    builtins: &[String],
    path_commands: &[String],
    dir_items: &[String],
) {
    let mut commands = vec![];
    commands.extend(language_keywords.iter().cloned());
    commands.extend(path_commands.iter().cloned());
    commands.extend(dir_items.iter().cloned());
    commands.extend(builtins.iter().cloned());

    let completer = Box::new(DefaultCompleter::new_with_wordlen(commands.clone(), 1));
    let menu = Box::new(ColumnarMenu::default().with_name("completion_menu"));

    let mut new_editor = mem::replace(line_editor, Reedline::create());

    new_editor = new_editor
        .with_completer(completer)
        .with_menu(ReedlineMenu::EngineCompleter(menu))
        .with_highlighter(Box::new(ExampleHighlighter::new(commands.clone())))
        .with_hinter(Box::new(DefaultHinter::default()));

    *line_editor = new_editor;
}
fn get_history_path() -> PathBuf {
    let mut path = home_dir().unwrap_or_else(|| PathBuf::from("."));
    path.push(".my_shell");
    std::fs::create_dir_all(&path).ok();
    path.push("history.txt");
    path
}
