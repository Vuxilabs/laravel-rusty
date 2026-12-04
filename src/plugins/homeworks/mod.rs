use std::env;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

pub fn run(args: Vec<String>) -> ExitCode {
    match execute(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Error: {error}");
            ExitCode::FAILURE
        }
    }
}

fn execute(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    match args.first().map(String::as_str) {
        Some("install") => {
            let name = args
                .get(1)
                .ok_or("Usage: local install <project-name> [--force]")?;
            install(name, args.iter().any(|arg| arg == "--force"))
        }
        Some("remove") => {
            let target = args
                .get(1)
                .ok_or("Usage: local remove <project-name|cleanup> [--force]")?;
            let force = args.iter().any(|arg| arg == "--force");
            if target == "cleanup" {
                cleanup(force)
            } else {
                remove(target, force)
            }
        }
        Some("list") => list_projects(),
        Some("--version") | Some("-V") => {
            println!("local {}", crate::VERSION);
            Ok(())
        }
        Some("help") | Some("--help") | Some("-h") | None => {
            print_help();
            Ok(())
        }
        Some(command) => Err(format!("Unknown command `{command}`. Run `local help`.").into()),
    }
}

fn install(name: &str, force: bool) -> Result<(), Box<dyn std::error::Error>> {
    if !valid_project_name(name) {
        return Err("Project name must start with a letter or number and contain only letters, numbers, `-`, or `_`".into());
    }

    let workspace = env::current_dir()?;
    let playground = workspace.join("playground");
    fs::create_dir_all(&playground)?;
    let playground = playground.canonicalize()?;
    let destination = playground.join(name);
    let has_scaffold = is_local_scaffold(&destination);

    if destination.exists() {
        if force {
            println!("Replacing {}", destination.display());
            remove_child(&playground, &destination)?;
        } else if !has_scaffold {
            return Err(format!(
                "{} exists and is not a framework project; use `--force` to replace it",
                destination.display()
            )
            .into());
        } else {
            println!("Resuming the existing local project.");
        }
    }

    println!(
        "Installing local framework package into {}",
        destination.display()
    );
    if !destination.exists() {
        crate::create_project(
            destination
                .to_str()
                .ok_or("Project path is not valid Unicode")?,
        )?;
    }

    println!("\nInstalling project dependencies...");
    run_in(&destination, "npm", &["install"])?;
    println!("\nBuilding the Laravel Rust application...");
    run_in(&destination, "cargo", &["build"])?;

    if has_app_key(&destination)? {
        println!("\nApplication key already exists; keeping it.");
    } else {
        println!("\nGenerating the local application key...");
        run_server_command(&destination, "key:generate")?;
    }

    println!("\nRunning the initial database migration...");
    run_server_command(&destination, "migrate")?;

    install_artisan_cli()?;

    println!("\nLocal install complete.");
    println!("  Project: {}", destination.display());
    println!("  Start:   cd playground/{name} && artisan dev");
    Ok(())
}

fn remove(name: &str, force: bool) -> Result<(), Box<dyn std::error::Error>> {
    if !valid_project_name(name) {
        return Err("Project name must start with a letter or number and contain only letters, numbers, `-`, or `_`".into());
    }
    let playground = canonical_playground(false)?;
    let target = playground.join(name);
    if !target.exists() {
        return Err(format!("{} does not exist", target.display()).into());
    }
    confirm(
        force,
        &format!("Remove local project `{name}` and all its files? [y/N] "),
    )?;
    remove_child(&playground, &target)?;
    println!("Removed playground/{name}");
    Ok(())
}

fn cleanup(force: bool) -> Result<(), Box<dyn std::error::Error>> {
    let playground = canonical_playground(false)?;
    confirm(
        force,
        "Remove every item inside playground/? This cannot be undone. [y/N] ",
    )?;

    for entry in fs::read_dir(&playground)? {
        remove_child(&playground, &entry?.path())?;
    }
    println!("Playground is empty.");
    Ok(())
}

fn canonical_playground(create: bool) -> Result<PathBuf, Box<dyn std::error::Error>> {
    let path = env::current_dir()?.join("playground");
    if create {
        fs::create_dir_all(&path)?;
    }
    if !path.is_dir() {
        return Err(format!("{} does not exist", path.display()).into());
    }
    Ok(path.canonicalize()?)
}

fn remove_child(playground: &Path, target: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let parent = target
        .parent()
        .ok_or("Refusing to remove the playground directory itself")?;
    if parent.canonicalize()? != playground {
        return Err(format!(
            "Refusing to remove a path outside playground/: {}",
            target.display()
        )
        .into());
    }
    remove_entry(target)?;
    Ok(())
}

fn remove_entry(path: &Path) -> io::Result<()> {
    let kind = fs::symlink_metadata(path)?.file_type();
    if kind.is_symlink() || kind.is_file() {
        fs::remove_file(path)
    } else if kind.is_dir() {
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    }
}

fn confirm(force: bool, prompt: &str) -> Result<(), Box<dyn std::error::Error>> {
    if force {
        return Ok(());
    }
    print!("{prompt}");
    io::stdout().flush()?;
    let mut answer = String::new();
    io::stdin().read_line(&mut answer)?;
    if matches!(answer.trim().to_ascii_lowercase().as_str(), "y" | "yes") {
        Ok(())
    } else {
        Err("Operation cancelled. Pass `--force` to skip this prompt.".into())
    }
}

fn install_artisan_cli() -> Result<(), Box<dyn std::error::Error>> {
    let cli = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("packages/cli");
    println!("\nInstalling the local TypeScript Artisan CLI...");
    run_in(&cli, "npm", &["install"])?;
    run_in(&cli, "npm", &["run", "build"])?;
    // Running `npm link` inside a package links its executable into npm's global
    // prefix. Newer npm versions reject the redundant `--global` flag here.
    run_in(&cli, "npm", &["link", "--force"])?;
    Ok(())
}

fn list_projects() -> Result<(), Box<dyn std::error::Error>> {
    let playground = env::current_dir()?.join("playground");
    if !playground.exists() {
        println!("No local projects installed. Run `local install <project-name>`. ");
        return Ok(());
    }
    let mut projects = fs::read_dir(playground)?
        .filter_map(Result::ok)
        .filter(|entry| is_local_scaffold(&entry.path()))
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect::<Vec<_>>();
    projects.sort();
    if projects.is_empty() {
        println!("No local projects installed.");
    } else {
        println!("Local projects in playground:");
        for project in projects {
            println!("  {project}");
        }
    }
    Ok(())
}

fn is_local_scaffold(path: &Path) -> bool {
    path.join("Cargo.toml").is_file()
        && path.join("server/lib.rs").is_file()
        && path.join(".laravel/cli/artisan.js").is_file()
}

fn valid_project_name(name: &str) -> bool {
    let mut characters = name.chars();
    characters
        .next()
        .is_some_and(|first| first.is_ascii_alphanumeric())
        && characters.all(|character| {
            character.is_ascii_alphanumeric() || character == '-' || character == '_'
        })
}

fn run_in(
    directory: &Path,
    command: &str,
    args: &[&str],
) -> Result<(), Box<dyn std::error::Error>> {
    let executable = if cfg!(windows) && command == "npm" {
        "npm.cmd"
    } else {
        command
    };
    let status = Command::new(executable)
        .args(args)
        .current_dir(directory)
        .status()?;
    if !status.success() {
        return Err(format!(
            "`{} {}` failed in {}",
            command,
            args.join(" "),
            directory.display()
        )
        .into());
    }
    Ok(())
}

fn run_server_command(directory: &Path, command: &str) -> Result<(), Box<dyn std::error::Error>> {
    let binary = directory.join("cargo/debug").join(if cfg!(windows) {
        "server.exe"
    } else {
        "server"
    });
    let status = Command::new(&binary)
        .arg(command)
        .current_dir(directory)
        .status()?;
    if !status.success() {
        return Err(format!(
            "Laravel Rust command `{command}` failed in {}",
            directory.display()
        )
        .into());
    }
    Ok(())
}

fn has_app_key(directory: &Path) -> Result<bool, Box<dyn std::error::Error>> {
    let env_file = fs::read_to_string(directory.join(".env"))?;
    Ok(env_file.lines().any(|line| {
        line.strip_prefix("APP_KEY=")
            .is_some_and(|value| !value.trim().is_empty())
    }))
}

fn print_help() {
    println!(
        "Local Laravel Rust plugin\n\nUsage:\n  local install <project-name> [--force]\n  local remove <project-name> [--force]\n  local remove cleanup [--force]\n  local list\n  local --version"
    );
}
