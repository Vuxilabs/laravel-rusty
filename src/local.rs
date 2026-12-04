use std::env;
use std::fs;
use std::path::Path;
use std::process::{Command, ExitCode};

fn main() -> ExitCode {
    match run(env::args().skip(1).collect()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Error: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: Vec<String>) -> Result<(), Box<dyn std::error::Error>> {
    match args.first().map(String::as_str) {
        Some("install") => install(args.get(1).ok_or("Usage: local install <project-name>")?),
        Some("list") => list_projects(),
        Some("--version") | Some("-V") => {
            println!("local {}", laravel_rust_davingm::VERSION);
            Ok(())
        }
        Some("help") | Some("--help") | Some("-h") | None => {
            print_help();
            Ok(())
        }
        Some(command) => Err(format!("Unknown command `{command}`. Run `local help`.").into()),
    }
}

fn install(name: &str) -> Result<(), Box<dyn std::error::Error>> {
    if !valid_project_name(name) {
        return Err("Project name must start with a letter or number and contain only letters, numbers, `-`, or `_`".into());
    }

    let workspace = env::current_dir()?;
    let playground = workspace.join("playground");
    let destination = playground.join(name);
    fs::create_dir_all(&playground)?;

    let has_scaffold = destination.join("Cargo.toml").is_file()
        && destination.join("server/lib.rs").is_file()
        && destination.join(".laravel/artisan.mjs").is_file();
    if destination.exists() && fs::read_dir(&destination)?.next().is_some() && !has_scaffold {
        return Err(format!(
            "{} already exists and is not a local scaffold",
            destination.display()
        )
        .into());
    }

    println!(
        "Installing local framework package into {}",
        destination.display()
    );
    if has_scaffold {
        println!("Resuming the existing local scaffold.");
    } else {
        laravel_rust_davingm::create_project(
            destination
                .to_str()
                .ok_or("Project path is not valid Unicode")?,
        )?;
    }

    println!("\nInstalling frontend dependencies...");
    run_in(&destination, npm_command(), &["install"])?;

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

    println!("\nLocal install complete.");
    println!("  Project: {}", destination.display());
    println!("  Start:   cd playground/{name} && artisan dev");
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
        .filter(|entry| entry.path().join("Cargo.toml").is_file())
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
    let binary = directory
        .join("cargo")
        .join("debug")
        .join(if cfg!(windows) {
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

fn npm_command() -> &'static str {
    "npm"
}

fn print_help() {
    println!(
        "Local Laravel Rust package manager\n\nUsage:\n  local install <project-name>  Scaffold and prepare a project in ./playground\n  local list                    List local playground projects\n  local --version"
    );
}
