use std::process::{Command, exit};
use crate::interptreter::sandboxed_eval;

#[derive(Debug)]
pub enum DonError {
    ElevationFailed(String),
    Io(std::io::Error),
}

impl From<std::io::Error> for DonError {
    fn from(e: std::io::Error) -> Self {
        DonError::Io(e)
    }
}

impl DonError {
    pub fn string(self) -> String {
        match self {
            DonError::ElevationFailed(s) => s,
            DonError::Io(e) => e.to_string(),
        }
    }
}

pub fn don(args: Vec<String>) -> Result<(), DonError> {
    if is_root() {
        mafia_banner();
        
        sandboxed_eval(&args.join(" "),None);
        return Ok(());
    }

    elevate_self(args)
}

#[cfg(target_family = "unix")]
fn is_root() -> bool {
    use nix::unistd::geteuid;
    geteuid() == 0
}

#[cfg(target_family = "windows")]
fn is_root() -> bool {
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    use windows_sys::Win32::Security::{GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation};
    use windows_sys::Win32::System::Threading::OpenProcessToken;
    use std::mem::size_of;

    unsafe {
        let mut token: isize = 0;
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return false;
        }

        let mut elevation = TOKEN_ELEVATION { TokenIsElevated: 0 };
        let mut ret_len = 0;
        if GetTokenInformation(
            token,
            TokenElevation,
            &mut elevation as *mut _ as *mut _,
            size_of::<TOKEN_ELEVATION>() as u32,
            &mut ret_len,
        ) == 0
        {
            return false;
        }

        elevation.TokenIsElevated != 0
    }
}

#[cfg(target_family = "unix")]
fn elevate_self(args: Vec<String>) -> Result<(), DonError> {
    let exe = std::env::current_exe().unwrap();
    let exe_path = exe.to_str().unwrap();

    let mut cmd_args = vec![exe_path.to_string()];
    cmd_args.extend(args);

    let status = Command::new("sudo")
        .args(&cmd_args)
        .status()
        .map_err(|e| DonError::ElevationFailed(format!("Failed to execute sudo: {}", e)))?;

    if !status.success() {
        return Err(DonError::ElevationFailed(format!("sudo failed with code {:?}", status.code())));
    }

    exit(status.code().unwrap_or(0));
}

#[cfg(target_family = "windows")]
fn elevate_self(args: Vec<String>) -> Result<(), DonError> {
    let check = Command::new("gsudo")
        .arg("--version")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status();

    match check {
        Ok(status) if status.success() => (),
        _ => {
            return Err(DonError::ElevationFailed(
                "gsudo is required but was not found. Install it via:\n  winget install gerardog.gsudo\nor\n  choco install gsudo".to_string()
            ));
        }
    }

    let exe = std::env::current_exe().unwrap();
    let exe_path = exe.to_str().unwrap();

    let mut cmd_args = vec![exe_path.to_string()];
    cmd_args.extend(args);

    let status = Command::new("gsudo")
        .args(&cmd_args)
        .status()
        .map_err(|e| DonError::ElevationFailed(format!("Failed to execute gsudo: {}", e)))?;

    if !status.success() {
        return Err(DonError::ElevationFailed(format!("gsudo failed with code {:?}", status.code())));
    }

    exit(status.code().unwrap_or(0));
}







fn mafia_banner() {
    println!("\x1b[95m
   ██████╗   ██████╗  ███╗   ██╗
   ██╔══██╗ ██╔═══██╗ ████╗  ██║
   ██║  ██║ ██║   ██║ ██╔██╗ ██║
   ██║  ██║ ██║   ██║ ██║╚██╗██║
   ██████╔╝ ╚██████╔╝ ██║ ╚████║
   ╚═════╝   ╚═════╝  ╚═╝  ╚═══╝
   \n

    \x1b[0m");
}
