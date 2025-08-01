use std::collections::HashMap;
use std::env;
use std::path::Path;
use std::io::{self, Write};
pub mod ls;
pub mod don;
pub mod cd;
pub(crate) mod ping;
pub(crate) mod netstat;
pub mod iconf;
pub mod sis;
pub mod grim;

pub struct ShellEnv {
    pub vars: HashMap<String, String>,
    pub aliases: HashMap<String, String>,
    
}

impl ShellEnv {
    pub fn new() -> Self {
        ShellEnv {
            vars: HashMap::new(),
            aliases: HashMap::new(),
        }
    }
}


pub fn run_builtin(
    shell_env: &mut ShellEnv,
    command: &str,
    args: &[&str],
) -> Result<bool, String> {
    match command {
        "cd" => {
            builtin_cd(args)
        }
        "exit" => {
            builtin_exit(args)
        }
        "export" => unsafe {
            builtin_export(shell_env, args)
        }
        "unset" => unsafe {
            builtin_unset(shell_env, args)
        }
        "alias" => {
            builtin_alias(shell_env, args)
        }
        "unalias" => {
            builtin_unalias(shell_env, args)
        }
        "pwd" => {
            builtin_pwd()
        }


        "echo" => builtin_echo(args),
        "ls" => builtin_ls(args),
        "cat" => builtin_cat(args),
        "grep" => builtin_grep(args),
        "clear" => builtin_clear(),
        "env" => builtin_env(shell_env),
        "type" => {
            if args.is_empty() {
                Err("type: missing argument".to_string())
            } else {
                builtin_type(args[0])
            }
        }
        _ => Ok(false), 
    }
}

fn builtin_clear() -> Result<bool, String> {
    
    print!("\x1B[2J\x1B[1;1H");
    io::stdout().flush().map_err(|e| e.to_string())?;
    Ok(true)
}

fn builtin_env(shell_env: &ShellEnv) -> Result<bool, String> {
    
    for (k, v) in shell_env.vars.iter() {
        println!("{}={}", k, v);
    }
    Ok(true)
}

fn builtin_type(command: &str) -> Result<bool, String> {
    
    let builtins = [
        "cd", "exit", "export", "unset", "alias", "unalias",
        "pwd", "echo", "ls", "cat", "grep", "clear", "env", "type",
    ];
    if builtins.contains(&command) {
        println!("{} is a shell builtin", command);
        Ok(true)
    } else {
        println!("{} is external or not found", command);
        Ok(true)
    }
}

use std::fs;

fn builtin_ls(args: &[&str]) -> Result<bool, String> {
    let path_str = if args.is_empty() { "." } else { args[0] };
    let path = Path::new(path_str);

    let entries = fs::read_dir(path).map_err(|e| format!("ls: cannot access '{}': {}", path_str, e))?;

    let mut names = vec![];

    for entry in entries {
        let entry = entry.map_err(|e| e.to_string())?;
        let file_name = entry.file_name();
        names.push(file_name.to_string_lossy().to_string());
    }
    names.sort();
    for name in names {
        println!("{}", name);
    }
    Ok(true)
}

use std::fs::File;
use std::io::{ BufRead, BufReader, Read};

fn builtin_cat(args: &[&str]) -> Result<bool, String> {
    if args.is_empty() {
        
        let stdin = io::stdin();
        let mut handle = stdin.lock();
        io::copy(&mut handle, &mut io::stdout()).map_err(|e| e.to_string())?;
        return Ok(true);
    }

    for file in args {
        let f = File::open(file).map_err(|e| format!("cat: {}: {}", file, e))?;
        let mut reader = BufReader::new(f);
        let mut buffer = Vec::new();
        reader.read_to_end(&mut buffer).map_err(|e| e.to_string())?;
        io::stdout().write_all(&buffer).map_err(|e| e.to_string())?;
    }
    println!("");
    Ok(true)
}

fn builtin_grep(args: &[&str]) -> Result<bool, String> {
    if args.is_empty() {
        return Err("grep: missing search pattern".to_string());
    }
    let pattern = args[0];
    let files = &args[1..];

    if files.is_empty() {
        
        let stdin = io::stdin();
        let reader = stdin.lock();
        print_matches(reader, pattern)?;
    } else {
        for file in files {
            let f = File::open(file).map_err(|e| format!("grep: {}: {}", file, e))?;
            let reader = BufReader::new(f);
            print_matches(reader, pattern)?;
        }
    }
    Ok(true)
}

fn print_matches<R: BufRead>(reader: R, pattern: &str) -> Result<(), String> {
    for line_result in reader.lines() {
        let line = line_result.map_err(|e| e.to_string())?;
        if line.contains(pattern) {
            println!("{}", line);
        }
    }
    Ok(())
}

fn builtin_echo(args: &[&str]) -> Result<bool, String> {
    
    let mut newline = true;
    let mut start = 0;
    if !args.is_empty() && args[0] == "-n" {
        newline = false;
        start = 1;
    }
    let output = args[start..].join(" ");
    if newline {
        println!("{}", output);
    } else {
        print!("{}", output);
        io::stdout().flush().map_err(|e| e.to_string())?;
    }
    Ok(true)
}

fn builtin_cd(args: &[&str]) -> Result<bool, String> {
    let target = if args.is_empty() {
        env::var("HOME").unwrap_or_else(|_| "/".to_string())
    } else {
        args[0].to_string()
    };

    let path = Path::new(&target);

    if let Err(e) = env::set_current_dir(&path) {
        Err(format!("cd: {}: {}", target, e))
    } else {
        Ok(true)
    }
}

fn builtin_exit(args: &[&str]) -> Result<bool, String> {
    let code = if !args.is_empty() {
        args[0].parse::<i32>().unwrap_or(0)
    } else {
        0
    };
    std::process::exit(code);
}

unsafe fn builtin_export(shell_env: &mut ShellEnv, args: &[&str]) -> Result<bool, String> {
    if args.is_empty() {
        
        for (k, v) in shell_env.vars.iter() {
            println!("{}={}", k, v);
        }
        return Ok(true);
    }

    for arg in args {
        if let Some(eq_pos) = arg.find('=') {
            let key = &arg[..eq_pos];
            let value = &arg[eq_pos + 1..];
            shell_env.vars.insert(key.to_string(), value.to_string());
            unsafe {
                env::set_var(key, value);
            }
        } else {
            return Err(format!("export: invalid argument '{}'", arg));
        }
    }
    Ok(true)
}


unsafe fn builtin_unset(shell_env: &mut ShellEnv, args: &[&str]) -> Result<bool, String> {
    if args.is_empty() {
        return Err("unset: missing argument".to_string());
    }
    for var in args {
        shell_env.vars.remove(*var);
        unsafe{
            env::remove_var(*var);
        }
    }
    Ok(true)
}

fn builtin_pwd() -> Result<bool, String> {
    match env::current_dir() {
        Ok(path) => {
            println!("{}", path.display());
            Ok(true)
        }
        Err(e) => Err(format!("pwd: {}", e)),
    }
}

pub fn expand_alias(input: &str, aliases: &std::collections::HashMap<String, String>) -> String {
    
    let mut parts = input.split_whitespace();
    if let Some(first) = parts.next() {
        if let Some(replacement) = aliases.get(first) {
            
            let rest = parts.collect::<Vec<&str>>().join(" ");
            if rest.is_empty() {
                replacement.clone()
            } else {
                format!("{} {}", replacement, rest)
            }
        } else {
            input.to_string()
        }
    } else {
        input.to_string()
    }
}

fn builtin_alias(shell_env: &mut ShellEnv, args: &[&str]) -> Result<bool, String> {
    if args.is_empty() {
        
        for (k, v) in shell_env.aliases.iter() {
            println!("alias {}='{}'", k, v);
        }
        return Ok(true);
    }

    for arg in args {
        if let Some(eq_pos) = arg.find('=') {
            let key = &arg[..eq_pos];
            let mut value = &arg[eq_pos + 1..];
            
            if (value.starts_with('\'') && value.ends_with('\'')) ||
                (value.starts_with('"') && value.ends_with('"')) {
                value = &value[1..value.len()-1];
            }
            shell_env.aliases.insert(key.to_string(), value.to_string());
        } else {
            return Err(format!("alias: invalid argument '{}'", arg));
        }
    }
    Ok(true)
}

fn builtin_unalias(shell_env: &mut ShellEnv, args: &[&str]) -> Result<bool, String> {
    if args.is_empty() {
        return Err("unalias: missing argument".to_string());
    }
    for key in args {
        shell_env.aliases.remove(*key);
    }
    Ok(true)
}