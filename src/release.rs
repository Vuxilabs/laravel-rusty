use std::env;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
struct Version(u64, u64, u64);

impl Version {
    fn parse(value: &str) -> Result<Self, Box<dyn std::error::Error>> {
        let value = value.trim().trim_start_matches('v');
        let mut parts = value.split('.');
        let major = parts.next().ok_or("Missing major version")?.parse()?;
        let minor = parts.next().ok_or("Missing minor version")?.parse()?;
        let patch = parts.next().ok_or("Missing patch version")?.parse()?;
        if parts.next().is_some() {
            return Err(
                format!("Unsupported version `{value}`; expected MAJOR.MINOR.PATCH").into(),
            );
        }
        Ok(Self(major, minor, patch))
    }

    fn bump(self, level: &str) -> Result<Self, Box<dyn std::error::Error>> {
        Ok(match level {
            "major" => Self(self.0 + 1, 0, 0),
            "minor" => Self(self.0, self.1 + 1, 0),
            "patch" => Self(self.0, self.1, self.2 + 1),
            _ => return Err("Choose major, minor, or patch".into()),
        })
    }
}

impl std::fmt::Display for Version {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}.{}.{}", self.0, self.1, self.2)
    }
}

fn main() -> ExitCode {
    match release() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Release stopped: {error}");
            ExitCode::FAILURE
        }
    }
}

fn release() -> Result<(), Box<dyn std::error::Error>> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    ensure_git_repository(&root)?;
    confirm_git_changes(&root)?;

    println!("\nChoose the framework release level:");
    println!("  1) major\n  2) minor\n  3) patch");
    let level = match prompt("Selection [1-3]: ")?.as_str() {
        "1" | "major" => "major",
        "2" | "minor" => "minor",
        "3" | "patch" => "patch",
        _ => return Err("Choose 1 (major), 2 (minor), or 3 (patch)".into()),
    };

    let manifest_path = root.join("Cargo.toml");
    let manifest_original = fs::read_to_string(&manifest_path)?;
    let lock_path = root.join("Cargo.lock");
    let lock_original = fs::read_to_string(&lock_path)?;
    let current_framework = Version::parse(package_version(&manifest_original)?)?;
    let next_framework = current_framework.bump(level)?;
    let tag = format!("v{next_framework}");
    if git(&root, &["tag", "--list", &tag])?.trim() == tag {
        return Err(format!("Tag `{tag}` already exists").into());
    }
    println!("Framework: {current_framework} -> {next_framework} ({level})");

    let template_path = root.join("templates/project/Cargo.toml.template");
    let template_original = fs::read_to_string(&template_path)?;
    let current_runtime = dependency_version(&template_original, "laravel-rust")?;
    let latest_runtime = latest_crate_version(&root, "laravel-rust")?;
    print_runtime_versions(&current_runtime, &latest_runtime);

    let mut template_updated = template_original.clone();
    if latest_runtime > Version::parse(&current_runtime)? {
        if confirm(
            "Update the scaffold to the latest Laravel Rust runtime? [Y/n] ",
            true,
        )? {
            template_updated = set_dependency_version(
                &template_original,
                "laravel-rust",
                &latest_runtime.to_string(),
            )?;
            println!("Checking a generated project against Laravel Rust {latest_runtime}...");
            check_scaffold(&root, &template_updated)?;
            println!("Scaffold check passed.");
        } else {
            println!("Keeping Laravel Rust {current_runtime} in the scaffold.");
        }
    } else {
        println!("The scaffold already targets the latest stable Laravel Rust version.");
        check_scaffold(&root, &template_original)?;
    }

    let manifest_updated = set_package_version(&manifest_original, &next_framework.to_string())?;
    let cli_manifest_path = root.join("packages/cli/package.json");
    let cli_manifest_original = fs::read_to_string(&cli_manifest_path)?;
    let cli_manifest_updated =
        set_json_version(&cli_manifest_original, &next_framework.to_string())?;
    let cli_lock_path = root.join("packages/cli/package-lock.json");
    let cli_lock_original = fs::read_to_string(&cli_lock_path)?;
    let cli_lock_updated = set_json_lock_versions(&cli_lock_original, &next_framework.to_string())?;
    let lock_updated = update_lockfile(&lock_original, &next_framework.to_string());

    fs::write(&template_path, &template_updated)?;
    fs::write(&manifest_path, &manifest_updated)?;
    fs::write(&lock_path, &lock_updated)?;
    fs::write(&cli_manifest_path, &cli_manifest_updated)?;
    fs::write(&cli_lock_path, &cli_lock_updated)?;

    println!("\nRunning release checks...");
    if !run_status(&root, "cargo", &["check", "--locked"])? {
        restore_file(&template_path, &template_original)?;
        restore_file(&manifest_path, &manifest_original)?;
        restore_file(&lock_path, &lock_original)?;
        restore_file(&cli_manifest_path, &cli_manifest_original)?;
        restore_file(&cli_lock_path, &cli_lock_original)?;
        return Err(
            "cargo check failed. Resolve the errors before creating a commit or tag.".into(),
        );
    }
    if !run_status(&root, "npm", &["run", "build", "--prefix", "packages/cli"])? {
        restore_file(&template_path, &template_original)?;
        restore_file(&manifest_path, &manifest_original)?;
        restore_file(&lock_path, &lock_original)?;
        restore_file(&cli_manifest_path, &cli_manifest_original)?;
        restore_file(&cli_lock_path, &cli_lock_original)?;
        return Err(
            "TypeScript CLI build failed. Resolve the errors before creating a commit or tag."
                .into(),
        );
    }

    println!("\nRelease files are ready. Review the Git changes before continuing.");
    if !confirm("Stage all changes with `git add -A`? [y/N] ", false)? {
        restore_file(&template_path, &template_original)?;
        restore_file(&manifest_path, &manifest_original)?;
        restore_file(&lock_path, &lock_original)?;
        restore_file(&cli_manifest_path, &cli_manifest_original)?;
        restore_file(&cli_lock_path, &cli_lock_original)?;
        return Err("Release cancelled; generated version changes were reverted.".into());
    }
    git_status(&root, &["add", "-A"])?;
    let default_message = format!("chore(release): {tag}");
    let message = prompt(&format!("Commit message [{default_message}]: "))?;
    let message = if message.trim().is_empty() {
        default_message
    } else {
        message
    };
    if !confirm(&format!("Create commit `{message}`? [Y/n] "), true)? {
        return Err("Release stopped before commit. Staged files were left for review.".into());
    }
    git_status(&root, &["commit", "-m", &message])?;

    if !confirm(&format!("Create annotated tag `{tag}`? [Y/n] "), true)? {
        return Err(format!("Commit created; tag `{tag}` was not created.").into());
    }
    git_status(&root, &["tag", "-a", &tag, "-m", &format!("Release {tag}")])?;

    if confirm("Push the commit and release tag to origin? [Y/n] ", true)? {
        let branch = git(&root, &["branch", "--show-current"])?;
        git_status(&root, &["push", "origin", branch.trim()])?;
        git_status(&root, &["push", "origin", &format!("refs/tags/{tag}")])?;
        println!("\nReleased {tag} and pushed it to origin.");
    } else {
        println!("\nRelease {tag} is committed and tagged locally; nothing was pushed.");
    }
    Ok(())
}

fn ensure_git_repository(root: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let git_root = git(root, &["rev-parse", "--show-toplevel"])?;
    if PathBuf::from(git_root.trim()).canonicalize()? != root.canonicalize()? {
        return Err("Run `cargo release` from this repository".into());
    }
    let branch = git(root, &["branch", "--show-current"])?;
    if branch.trim().is_empty() {
        return Err("A release needs a checked-out branch; HEAD is detached".into());
    }
    git(root, &["remote", "get-url", "origin"])?;
    Ok(())
}

fn confirm_git_changes(root: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let status = git(root, &["status", "--porcelain"])?;
    if status
        .lines()
        .any(|line| line.starts_with("UU") || line.starts_with("AA"))
    {
        return Err("Git has unresolved merge conflicts. Resolve them before releasing.".into());
    }
    if status.trim().is_empty() {
        println!("Git check: working tree is clean.");
        return Ok(());
    }
    let staged = git(root, &["diff", "--cached", "--name-only"])?;
    let unstaged = git(root, &["diff", "--name-only"])?;
    let untracked = status.lines().any(|line| line.starts_with("??"));
    if !staged.trim().is_empty() {
        println!("Already staged:\n{staged}");
    }
    if !unstaged.trim().is_empty() || untracked {
        println!("Unstaged or untracked changes:\n{status}");
        if !confirm(
            "Add all remaining changes with `git add -A` before release? [y/N] ",
            false,
        )? {
            return Err(
                "Stage the changes you want included, then run `cargo release` again.".into(),
            );
        }
        git_status(root, &["add", "-A"])?;
    } else {
        println!("Git check: all existing changes are already staged.");
    }
    Ok(())
}

fn latest_crate_version(root: &Path, name: &str) -> Result<Version, Box<dyn std::error::Error>> {
    let output = Command::new("cargo")
        .args(["search", name, "--limit", "20"])
        .current_dir(root)
        .output()?;
    if !output.status.success() {
        return Err("Could not query crates.io. Check network access and try again.".into());
    }
    let text = String::from_utf8(output.stdout)?;
    for line in text.lines() {
        let Some((package, value)) = line.split_once('=') else {
            continue;
        };
        if package.trim() == name {
            let version = value
                .trim()
                .trim_start_matches('"')
                .split('"')
                .next()
                .unwrap_or_default();
            return Version::parse(version);
        }
    }
    Err(format!("Could not find `{name}` in the crates.io search results").into())
}

fn print_runtime_versions(current: &str, latest: &Version) {
    println!("Laravel Rust OG runtime:");
    println!("  current: \x1b[31m{current}\x1b[0m");
    println!("  latest:  \x1b[32m{latest}\x1b[0m");
}

fn check_scaffold(root: &Path, manifest: &str) -> Result<(), Box<dyn std::error::Error>> {
    let id = format!("laravel-rusty-release-check-{}", std::process::id());
    let directory = env::temp_dir().join(id);
    if directory.exists() {
        return Err(format!(
            "Refusing to reuse existing release-check directory {}",
            directory.display()
        )
        .into());
    }
    fs::create_dir_all(&directory)?;
    let result = (|| -> Result<bool, Box<dyn std::error::Error>> {
        copy_template_tree(&root.join("templates/project"), &directory)?;
        let cargo_template = directory.join("Cargo.toml.template");
        fs::write(
            directory.join("Cargo.toml"),
            manifest.replace("__PROJECT_NAME__", "laravel-rusty-release-check"),
        )?;
        if cargo_template.exists() {
            fs::remove_file(cargo_template)?;
        }
        fs::copy(directory.join(".env.example"), directory.join(".env"))?;
        let cli = directory.join(".laravel/cli");
        fs::create_dir_all(&cli)?;
        fs::copy(
            root.join("packages/cli/dist/artisan.js"),
            cli.join("artisan.js"),
        )?;
        run_status(&directory, "cargo", &["check"])
    })();
    let cleanup = fs::remove_dir_all(&directory);
    match (result, cleanup) {
        (Ok(true), Ok(())) => Ok(()),
        (Ok(false), Ok(())) => Err("The generated scaffold does not compile with the requested Laravel Rust version. Fix the compatibility issue before updating the framework.".into()),
        (Err(error), _) => Err(error),
        (Ok(true), Err(error)) => Err(error.into()),
        (Ok(false), Err(error)) => Err(error.into()),
    }
}

fn copy_template_tree(source: &Path, destination: &Path) -> io::Result<()> {
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let source_path = entry.path();
        let name = entry.file_name();
        let destination_path = destination.join(&name);
        if entry.file_type()?.is_dir() {
            fs::create_dir_all(&destination_path)?;
            copy_template_tree(&source_path, &destination_path)?;
        } else {
            let mut contents = fs::read_to_string(&source_path).unwrap_or_default();
            contents = contents.replace("__PROJECT_NAME__", "laravel-rusty-release-check");
            fs::write(destination_path, contents)?;
        }
    }
    Ok(())
}

fn package_version(manifest: &str) -> Result<&str, Box<dyn std::error::Error>> {
    let mut in_package = false;
    for line in manifest.lines() {
        if line.trim() == "[package]" {
            in_package = true;
            continue;
        }
        if line.starts_with('[') {
            in_package = false;
        }
        if in_package && line.trim_start().starts_with("version") {
            return quoted_value(line)
                .ok_or_else(|| "Invalid package version in Cargo.toml".into());
        }
    }
    Err("Missing [package] version in Cargo.toml".into())
}

fn dependency_version(
    manifest: &str,
    dependency: &str,
) -> Result<String, Box<dyn std::error::Error>> {
    let line = manifest
        .lines()
        .find(|line| line.trim_start().starts_with(&format!("{dependency} =")))
        .ok_or_else(|| format!("Missing `{dependency}` dependency in scaffold Cargo.toml"))?;
    quoted_value(line)
        .map(str::to_owned)
        .ok_or_else(|| format!("Invalid `{dependency}` version requirement").into())
}

fn quoted_value(line: &str) -> Option<&str> {
    let start = line.find('"')? + 1;
    let rest = &line[start..];
    Some(&rest[..rest.find('"')?])
}

fn set_dependency_version(
    manifest: &str,
    dependency: &str,
    version: &str,
) -> Result<String, Box<dyn std::error::Error>> {
    let mut output = String::new();
    let mut found = false;
    for line in manifest.lines() {
        if line.trim_start().starts_with(&format!("{dependency} =")) {
            let start = line.find('"').ok_or("Invalid dependency version")? + 1;
            let end = start
                + line[start..]
                    .find('"')
                    .ok_or("Invalid dependency version")?;
            output.push_str(&line[..start]);
            output.push_str(version);
            output.push_str(&line[end..]);
            found = true;
        } else {
            output.push_str(line);
        }
        output.push('\n');
    }
    if !found {
        return Err(format!("Missing `{dependency}` dependency").into());
    }
    Ok(output)
}

fn set_package_version(
    manifest: &str,
    version: &str,
) -> Result<String, Box<dyn std::error::Error>> {
    let old = package_version(manifest)?;
    let marker = format!("version = \"{old}\"");
    let replacement = format!("version = \"{version}\"");
    Ok(manifest.replacen(&marker, &replacement, 1))
}

fn set_json_version(json: &str, version: &str) -> Result<String, Box<dyn std::error::Error>> {
    let Some(line) = json
        .lines()
        .find(|line| line.trim_start().starts_with("\"version\""))
    else {
        return Err("Missing version in packages/cli/package.json".into());
    };
    let old = line
        .split_once(':')
        .and_then(|(_, value)| quoted_value(value))
        .ok_or("Invalid CLI package version")?;
    Ok(json.replacen(
        &format!("\"version\": \"{old}\""),
        &format!("\"version\": \"{version}\""),
        1,
    ))
}

fn set_json_lock_versions(json: &str, version: &str) -> Result<String, Box<dyn std::error::Error>> {
    let first_version_line = json
        .lines()
        .find(|line| line.trim_start().starts_with("\"version\""))
        .ok_or("Missing version in packages/cli/package-lock.json")?;
    let current = first_version_line
        .split_once(':')
        .and_then(|(_, value)| quoted_value(value))
        .ok_or("Invalid CLI lockfile version")?;
    let marker = format!("\"version\": \"{current}\"");
    let replacement = format!("\"version\": \"{version}\"");
    let (updated, replacements) = replace_n(&json, &marker, &replacement, 2);
    if replacements < 2 {
        return Err("Expected both root package versions in packages/cli/package-lock.json".into());
    }
    Ok(updated)
}

fn replace_n(input: &str, marker: &str, replacement: &str, count: usize) -> (String, usize) {
    let mut output = String::with_capacity(input.len());
    let mut remainder = input;
    let mut replacements = 0;
    while replacements < count {
        let Some(index) = remainder.find(marker) else {
            break;
        };
        output.push_str(&remainder[..index]);
        output.push_str(replacement);
        remainder = &remainder[index + marker.len()..];
        replacements += 1;
    }
    output.push_str(remainder);
    (output, replacements)
}

fn update_lockfile(lock: &str, version: &str) -> String {
    let mut output = String::new();
    let mut in_first_package = false;
    let mut first_package = true;
    for line in lock.lines() {
        if line.trim() == "[[package]]" {
            in_first_package = first_package;
            first_package = false;
        }
        if in_first_package && line.trim_start().starts_with("name =") {
            output.push_str("name = \"laravel-rusty\"");
        } else if in_first_package && line.trim_start().starts_with("version =") {
            output.push_str(&format!("version = \"{version}\""));
        } else {
            output.push_str(line);
        }
        output.push('\n');
    }
    output
}

fn restore_file(path: &Path, contents: &str) -> io::Result<()> {
    fs::write(path, contents)
}

fn prompt(question: &str) -> io::Result<String> {
    print!("{question}");
    io::stdout().flush()?;
    let mut value = String::new();
    io::stdin().read_line(&mut value)?;
    Ok(value.trim().to_owned())
}

fn confirm(question: &str, default_yes: bool) -> io::Result<bool> {
    let answer = prompt(question)?.to_ascii_lowercase();
    Ok(match answer.as_str() {
        "y" | "yes" => true,
        "n" | "no" => false,
        _ => default_yes,
    })
}

fn git(root: &Path, args: &[&str]) -> Result<String, Box<dyn std::error::Error>> {
    let output = Command::new(git_executable())
        .args(args)
        .current_dir(root)
        .output()?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr)
            .trim()
            .to_owned()
            .into());
    }
    Ok(String::from_utf8(output.stdout)?)
}

fn git_status(root: &Path, args: &[&str]) -> Result<(), Box<dyn std::error::Error>> {
    let status = Command::new(git_executable())
        .args(args)
        .current_dir(root)
        .status()?;
    if !status.success() {
        return Err(format!("git {} failed", args.join(" ")).into());
    }
    Ok(())
}

fn git_executable() -> PathBuf {
    if let Some(path) = env::var_os("GIT_EXECUTABLE") {
        return PathBuf::from(path);
    }
    if cfg!(windows) {
        let candidates = [
            env::var_os("ProgramFiles").map(|root| PathBuf::from(root).join("Git/cmd/git.exe")),
            env::var_os("ProgramFiles(x86)")
                .map(|root| PathBuf::from(root).join("Git/cmd/git.exe")),
            Some(PathBuf::from(r"C:\Program Files\Git\cmd\git.exe")),
        ];
        if let Some(path) = candidates.into_iter().flatten().find(|path| path.is_file()) {
            return path;
        }
    }
    PathBuf::from("git")
}

fn run_status(
    root: &Path,
    command: &str,
    args: &[&str],
) -> Result<bool, Box<dyn std::error::Error>> {
    let executable = if cfg!(windows) && command == "npm" {
        "npm.cmd"
    } else {
        command
    };
    let status = Command::new(executable)
        .args(args)
        .current_dir(root)
        .status()?;
    Ok(status.success())
}
