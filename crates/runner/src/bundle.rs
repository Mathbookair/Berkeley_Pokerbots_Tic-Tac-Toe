//! Validate bot bundles and stage fresh copies for local runs.

use bot_protocol::VERSION;
use serde::Deserialize;
use std::collections::HashSet;
use std::fmt;
use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use tempfile::TempDir;
use tokio::process::Command;
use zip::ZipArchive;

const MAX_ZIP_BYTES: u64 = 25 * 1024 * 1024;
const MAX_EXPANDED_BYTES: u64 = 100 * 1024 * 1024;
const MAX_ENTRIES: usize = 4096;
const MAX_MANIFEST_BYTES: u64 = 16 * 1024;
const MAX_PATH_DEPTH: usize = 64;

#[derive(Clone, Copy, Debug, Deserialize)]
enum Runtime {
    #[serde(rename = "python3")]
    Python,
    #[serde(rename = "native")]
    Native,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    protocol_version: u32,
    runtime: Runtime,
    entrypoint: String,
}

#[derive(Debug, thiserror::Error)]
pub enum BundleError {
    #[error(transparent)]
    Io(#[from] io::Error),
    #[error("invalid ZIP: {0}")]
    Zip(#[from] zip::result::ZipError),
    #[error("invalid bot.toml: {0}")]
    Manifest(#[from] toml::de::Error),
    #[error("{0}")]
    Invalid(String),
}

#[derive(Debug)]
pub struct Bundle {
    staged: TempDir,
    manifest: Manifest,
    label: String,
}

impl Bundle {
    pub fn load(path: &Path) -> Result<Self, BundleError> {
        let staged = tempfile::Builder::new()
            .prefix("pokerbots-bundle-")
            .tempdir()?;
        let metadata = fs::symlink_metadata(path)?;
        if metadata.is_dir() {
            copy_tree(path, staged.path(), &mut Budget::default(), 0)?;
        } else if metadata.is_file() {
            if metadata.len() > MAX_ZIP_BYTES {
                return Err(invalid("ZIP exceeds the 25 MiB limit"));
            }
            extract_zip(path, staged.path())?;
        } else {
            return Err(invalid("expected a folder or a regular ZIP file"));
        }

        let manifest_path = staged.path().join("bot.toml");
        if !manifest_path.is_file() {
            return Err(invalid("missing root bot.toml"));
        }
        let mut text = String::new();
        File::open(manifest_path)?
            .take(MAX_MANIFEST_BYTES + 1)
            .read_to_string(&mut text)?;
        if text.len() as u64 > MAX_MANIFEST_BYTES {
            return Err(invalid("bot.toml exceeds the 16 KiB limit"));
        }
        let manifest: Manifest = toml::from_str(&text)?;
        if manifest.protocol_version != VERSION {
            return Err(invalid(format!("protocol_version must be {VERSION}")));
        }
        let entrypoint = staged.path().join(safe_relative(&manifest.entrypoint)?);
        if !entrypoint.is_file() {
            return Err(invalid(format!(
                "entrypoint is not a regular file: {}",
                manifest.entrypoint
            )));
        }
        if matches!(manifest.runtime, Runtime::Native) {
            validate_native(&entrypoint)?;
        }

        let label = path
            .file_name()
            .unwrap_or(path.as_os_str())
            .to_string_lossy()
            .into_owned();
        Ok(Self {
            staged,
            manifest,
            label,
        })
    }

    pub(crate) fn command(&self, cwd: &Path) -> Result<Command, BundleError> {
        if matches!(self.manifest.runtime, Runtime::Native)
            && !cfg!(all(target_os = "linux", target_arch = "x86_64"))
        {
            return Err(invalid("native bots require a Linux x86-64 runner"));
        }
        copy_tree(self.staged.path(), cwd, &mut Budget::default(), 0)?;
        let entrypoint = cwd.join(&self.manifest.entrypoint);
        let mut command = match self.manifest.runtime {
            Runtime::Python => {
                let mut command = Command::new("python3");
                command.arg("-u").arg("-B").arg(entrypoint);
                command
            }
            Runtime::Native => {
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    fs::set_permissions(&entrypoint, fs::Permissions::from_mode(0o700))?;
                }
                Command::new(entrypoint)
            }
        };
        command.current_dir(cwd);
        Ok(command)
    }
}

impl fmt::Display for Bundle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.label)
    }
}

fn invalid(message: impl Into<String>) -> BundleError {
    BundleError::Invalid(message.into())
}

fn safe_relative(name: &str) -> Result<PathBuf, BundleError> {
    let mut path = PathBuf::new();
    for (depth, component) in name.split('/').enumerate() {
        if depth >= MAX_PATH_DEPTH
            || matches!(component, "" | "." | "..")
            || component
                .chars()
                .any(|c| c == '\\' || c == ':' || c.is_control())
        {
            return Err(invalid(format!("unsafe bundle path: {name:?}")));
        }
        path.push(component);
    }
    Ok(path)
}

fn validate_native(entrypoint: &Path) -> Result<(), BundleError> {
    let mut header = [0; 20];
    let read = File::open(entrypoint)?.read_exact(&mut header);
    if read.is_err()
        || header[..6] != *b"\x7fELF\x02\x01"
        || !matches!(u16::from_le_bytes([header[16], header[17]]), 2 | 3)
        || u16::from_le_bytes([header[18], header[19]]) != 62
    {
        return Err(invalid(
            "native entrypoint must be a Linux x86-64 ELF executable",
        ));
    }
    Ok(())
}

#[derive(Default)]
struct Budget {
    bytes: u64,
    entries: usize,
}

impl Budget {
    fn entry(&mut self) -> Result<(), BundleError> {
        self.entries += 1;
        if self.entries > MAX_ENTRIES {
            return Err(invalid("bundle exceeds the 4096-entry limit"));
        }
        Ok(())
    }

    fn write_file(&mut self, source: impl Read, path: &Path) -> Result<(), BundleError> {
        let mut output = File::create_new(path)?;
        let remaining = MAX_EXPANDED_BYTES - self.bytes;
        let bytes = io::copy(&mut source.take(remaining + 1), &mut output)?;
        if bytes > remaining {
            return Err(invalid("expanded bundle exceeds the 100 MiB limit"));
        }
        self.bytes += bytes;
        Ok(())
    }
}

fn copy_tree(
    source: &Path,
    target: &Path,
    budget: &mut Budget,
    depth: usize,
) -> Result<(), BundleError> {
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        budget.entry()?;
        let name = entry.file_name();
        let name = name
            .to_str()
            .ok_or_else(|| invalid("bundle names must be UTF-8"))?;
        let target = target.join(safe_relative(name)?);
        let kind = entry.file_type()?;
        if depth >= MAX_PATH_DEPTH {
            return Err(invalid("bundle directory nesting is too deep"));
        }
        if kind.is_dir() {
            fs::create_dir(&target)?;
            copy_tree(&entry.path(), &target, budget, depth + 1)?;
        } else if kind.is_file() {
            budget.write_file(File::open(entry.path())?, &target)?;
        } else {
            return Err(invalid(format!(
                "symlinks and special files are not allowed: {name}"
            )));
        }
    }
    Ok(())
}

fn extract_zip(source: &Path, target: &Path) -> Result<(), BundleError> {
    let mut input = File::open(source)?;
    let mut zip = ZipArchive::new(input.try_clone()?)?;
    // ZipArchive indexes by name and can collapse identical central directory entries.
    if count_zip_entries(&mut input, zip.central_directory_start())? != zip.len() {
        return Err(invalid("duplicate or inconsistent ZIP paths"));
    }
    let mut budget = Budget::default();
    let mut seen = HashSet::new();
    for index in 0..zip.len() {
        let entry = zip.by_index(index)?;
        budget.entry()?;
        let directory = entry.is_dir();
        let path = if directory {
            entry.name().strip_suffix('/').unwrap_or(entry.name())
        } else {
            entry.name()
        };
        let path = safe_relative(path)?;
        if !seen.insert(path.clone()) {
            return Err(invalid(format!("duplicate ZIP path: {}", path.display())));
        }
        let mode_type = entry.unix_mode().unwrap_or_default() & 0o170000;
        let regular_type = if directory { 0o040000 } else { 0o100000 };
        if mode_type != 0 && mode_type != regular_type {
            return Err(invalid(format!(
                "symlinks and special files are not allowed: {}",
                path.display()
            )));
        }
        let output = target.join(path);
        if directory {
            fs::create_dir_all(output)?;
        } else {
            fs::create_dir_all(output.parent().expect("staged file has a parent"))?;
            budget.write_file(entry, &output)?;
        }
    }
    Ok(())
}

fn count_zip_entries(input: &mut File, start: u64) -> Result<usize, BundleError> {
    input.seek(SeekFrom::Start(start))?;
    let mut count = 0;
    loop {
        let mut signature = [0; 4];
        input.read_exact(&mut signature)?;
        if signature != *b"PK\x01\x02" {
            return Ok(count);
        }
        count += 1;
        if count > MAX_ENTRIES {
            return Err(invalid("bundle exceeds the 4096-entry limit"));
        }
        let mut header = [0; 42];
        input.read_exact(&mut header)?;
        // Lengths of the filename, extra field and file comment in the central header.
        let variable_len: i64 = [24, 26, 28]
            .into_iter()
            .map(|index| i64::from(u16::from_le_bytes([header[index], header[index + 1]])))
            .sum();
        input.seek(SeekFrom::Current(variable_len))?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expanded_budget_counts_actual_written_bytes() {
        let root = tempfile::tempdir().unwrap();
        let mut budget = Budget {
            bytes: MAX_EXPANDED_BYTES - 4,
            entries: 0,
        };
        let result = budget.write_file(&b"123456"[..], &root.path().join("expanded"));
        assert!(result.unwrap_err().to_string().contains("100 MiB"));
    }
}
