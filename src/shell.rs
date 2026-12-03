use std::env;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub struct Profile {
    pub id: &'static str,
    pub name: &'static str,
    pub program: PathBuf,
    pub args: Vec<OsString>,
}

impl Profile {
    pub fn command_builder(&self) -> portable_pty::CommandBuilder {
        let mut cmd = portable_pty::CommandBuilder::new(&self.program);
        for arg in &self.args {
            cmd.arg(arg);
        }
        cmd
    }
}

pub fn profiles() -> Vec<Profile> {
    if cfg!(windows) {
        windows_profiles()
    } else {
        unix_profiles()
    }
}

pub fn find_profile(id: Option<&str>) -> Option<Profile> {
    let all = profiles();
    if let Some(id) = id {
        if let Some(profile) = all.iter().find(|profile| profile.id == id) {
            return Some(profile.clone());
        }
    }
    all.into_iter().next()
}

fn unix_profiles() -> Vec<Profile> {
    let mut out = Vec::new();
    let shell = env::var("SHELL").unwrap_or_default();
    if shell.ends_with("/zsh") || shell == "zsh" {
        push_unix(&mut out, "zsh", "Zsh", shell.clone());
    }
    if shell.ends_with("/bash") || shell == "bash" {
        push_unix(&mut out, "bash", "Bash", shell);
    }
    if out.is_empty() {
        for (id, name, path) in [
            ("zsh", "Zsh", "/bin/zsh"),
            ("bash", "Bash", "/bin/bash"),
            ("sh", "Shell", "/bin/sh"),
        ] {
            if Path::new(path).exists() {
                push_unix(&mut out, id, name, path.to_string());
            }
        }
    }
    if out.is_empty() {
        out.push(Profile {
            id: "sh",
            name: "Shell",
            program: PathBuf::from("/bin/sh"),
            args: vec![OsString::from("-l")],
        });
    }
    out
}

fn push_unix(out: &mut Vec<Profile>, id: &'static str, name: &'static str, program: String) {
    if out
        .iter()
        .any(|profile| profile.program == PathBuf::from(&program))
    {
        return;
    }
    out.push(Profile {
        id,
        name,
        program: PathBuf::from(program),
        args: vec![OsString::from("-l")],
    });
}

fn windows_profiles() -> Vec<Profile> {
    let mut out = Vec::new();

    if let Some(program) = find_in_path("pwsh.exe") {
        out.push(Profile {
            id: "pwsh",
            name: "PowerShell 7",
            program,
            args: vec![OsString::from("-NoLogo")],
        });
    }
    if let Some(program) = find_in_path("powershell.exe") {
        out.push(Profile {
            id: "powershell",
            name: "PowerShell 5.1",
            program,
            args: vec![OsString::from("-NoLogo")],
        });
    }
    if let Some(program) = git_bash_path() {
        out.push(Profile {
            id: "gitbash",
            name: "Git Bash",
            program,
            args: vec![OsString::from("--login"), OsString::from("-i")],
        });
    }
    if let Some(program) = find_in_path("cmd.exe") {
        out.push(Profile {
            id: "cmd",
            name: "Command Prompt",
            program,
            args: Vec::new(),
        });
    }
    if let Some(program) = find_in_path("wsl.exe") {
        out.push(Profile {
            id: "wsl",
            name: "WSL",
            program,
            args: Vec::new(),
        });
    }

    if out.is_empty() {
        out.push(Profile {
            id: "cmd",
            name: "Command Prompt",
            program: PathBuf::from("cmd.exe"),
            args: Vec::new(),
        });
    }
    out
}

fn git_bash_path() -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if let Ok(program_files) = env::var("ProgramFiles") {
        candidates.push(
            PathBuf::from(program_files)
                .join("Git")
                .join("bin")
                .join("bash.exe"),
        );
    }
    if let Ok(program_files) = env::var("ProgramFiles(x86)") {
        candidates.push(
            PathBuf::from(program_files)
                .join("Git")
                .join("bin")
                .join("bash.exe"),
        );
    }
    if let Ok(local) = env::var("LOCALAPPDATA") {
        candidates.push(
            PathBuf::from(local)
                .join("Programs")
                .join("Git")
                .join("bin")
                .join("bash.exe"),
        );
    }
    candidates.into_iter().find(|path| path.exists())
}

pub fn find_in_path(name: &str) -> Option<PathBuf> {
    if let Some(path) = Path::new(name).is_absolute().then(|| PathBuf::from(name)) {
        if path.exists() {
            return Some(path);
        }
    }
    let path_var = env::var_os("PATH")?;
    for dir in env::split_paths(&path_var) {
        let candidate = dir.join(name);
        if candidate.exists() {
            return Some(candidate);
        }
        if cfg!(windows) && !name.to_ascii_lowercase().ends_with(".exe") {
            let with_exe = dir.join(format!("{name}.exe"));
            if with_exe.exists() {
                return Some(with_exe);
            }
        }
    }
    None
}

/// Incrementally extracts OSC 7 (`file://host/path`) working directory reports.
pub struct Osc7Scanner {
    tail: Vec<u8>,
}

impl Default for Osc7Scanner {
    fn default() -> Self {
        Self::new()
    }
}

impl Osc7Scanner {
    pub fn new() -> Self {
        Self { tail: Vec::new() }
    }

    pub fn scan(&mut self, chunk: &[u8]) -> Option<String> {
        self.tail.extend_from_slice(chunk);
        if self.tail.len() > 16 * 1024 {
            let excess = self.tail.len() - 8 * 1024;
            self.tail.drain(..excess);
        }

        let mut result = None;
        let mut cursor = 0usize;
        while let Some(pos) = find_bytes(&self.tail[cursor..], b"\x1b]7;") {
            let start = cursor + pos + 4;
            let mut end = None;
            let mut next = self.tail.len();
            let mut index = start;
            while index < self.tail.len() {
                if self.tail[index] == 0x07 {
                    end = Some(index);
                    next = index + 1;
                    break;
                }
                if self.tail[index] == 0x1b && self.tail.get(index + 1) == Some(&b'\\') {
                    end = Some(index);
                    next = index + 2;
                    break;
                }
                index += 1;
            }
            if let Some(end) = end {
                if let Some(path) = parse_osc7(&self.tail[start..end]) {
                    result = Some(path);
                }
                cursor = next;
            } else {
                break;
            }
        }

        if cursor > 8 {
            self.tail.drain(..cursor - 8);
        }
        result
    }
}

fn find_bytes(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || haystack.len() < needle.len() {
        return None;
    }
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

fn parse_osc7(payload: &[u8]) -> Option<String> {
    let text = String::from_utf8_lossy(payload);
    let after = text.strip_prefix("file://").unwrap_or(&text);
    let path = match after.find('/') {
        Some(index) => &after[index..],
        None => return None,
    };
    let decoded = percent_decode(path);
    if cfg!(windows) {
        let bytes = decoded.as_bytes();
        if bytes.len() >= 3
            && bytes[0] == b'/'
            && bytes[1].is_ascii_alphabetic()
            && bytes[2] == b':'
        {
            return Some(decoded[1..].to_string());
        }
    }
    Some(decoded)
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' && index + 2 < bytes.len() {
            if let (Some(high), Some(low)) =
                (hex_value(bytes[index + 1]), hex_value(bytes[index + 2]))
            {
                out.push(high * 16 + low);
                index += 3;
                continue;
            }
        }
        out.push(bytes[index]);
        index += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_value(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_osc7_path() {
        assert_eq!(
            parse_osc7(b"file:///Users/me/a%20b").as_deref(),
            Some("/Users/me/a b")
        );
    }

    #[test]
    fn scanner_handles_split_sequences() {
        let mut scanner = Osc7Scanner::new();
        assert!(scanner.scan(b"\x1b]7;file://host/Use").is_none());
        let path = scanner.scan(b"rs/me\x07");
        assert_eq!(path.as_deref(), Some("/Users/me"));
    }
}

pub fn git_branch(cwd: &Path) -> Option<String> {
    let mut dir = Some(cwd);
    for _ in 0..24 {
        let current = dir?;
        let git = current.join(".git");
        if git.is_dir() {
            return read_head(&git.join("HEAD"));
        }
        if git.is_file() {
            let content = std::fs::read_to_string(&git).ok()?;
            let git_dir = content.strip_prefix("gitdir:")?.trim();
            let path = if Path::new(git_dir).is_absolute() {
                PathBuf::from(git_dir)
            } else {
                current.join(git_dir)
            };
            return read_head(&path.join("HEAD"));
        }
        dir = current.parent();
    }
    None
}

fn read_head(path: &Path) -> Option<String> {
    let content = std::fs::read_to_string(path).ok()?;
    let content = content.trim();
    if let Some(reference) = content.strip_prefix("ref: refs/heads/") {
        return Some(reference.to_string());
    }
    if content.len() >= 7 {
        return Some(content[..7].to_string());
    }
    None
}

pub fn display_cwd(cwd: &Path) -> String {
    let text = cwd.to_string_lossy().to_string();
    if let Some(home) = dirs::home_dir() {
        let home = home.to_string_lossy();
        if let Some(rest) = text.strip_prefix(home.as_ref()) {
            if rest.is_empty() {
                return "~".to_string();
            }
            if rest.starts_with('/') || rest.starts_with('\\') {
                return format!("~{rest}");
            }
        }
    }
    text
}
