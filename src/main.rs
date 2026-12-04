use std::path::Path;
use std::{env, fs};

fn main() {
    if let Err(error) = run(env::args().skip(1).collect()) {
        eprintln!("Error: {error}");
        std::process::exit(1);
    }
}

fn run(args: Vec<String>) -> Result<(), Box<dyn std::error::Error>> {
    match args.first().map(String::as_str) {
        Some("new") => laravel_rust_davingm::create_project(
            args.get(1).ok_or("Usage: artisan new <directory>")?,
        ),
        Some("make") => make_file(&args[1..]),
        Some("dev") | Some("migrate") | Some("route:list") | Some("list") => forward_command(&args),
        Some("--version") | Some("-V") => {
            println!("artisan {}", laravel_rust_davingm::VERSION);
            Ok(())
        }
        Some("help") | Some("--help") | Some("-h") | None => {
            print_help();
            Ok(())
        }
        Some(_) => forward_command(&args),
    }
}

fn make_file(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    let kind = args
        .first()
        .ok_or("Usage: artisan make <model|handler|middleware|listener> <Name>")?;
    let name = args.get(1).ok_or("Please provide a name")?;
    if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return Err("Use only ASCII letters, numbers, and underscores in generated names".into());
    }
    let module = snake_case(name);
    let (directory, source) = match kind.as_str() {
        "model" => (
            "server/models",
            format!(
                "use laravel::model::model;\n\n#[model]\npub struct {name} {{\n    pub id: u64,\n}}\n"
            ),
        ),
        "handler" => (
            "server/handlers",
            format!(
                "use laravel::inertia::{{self, Page}};\n\npub async fn show() -> Page {{\n    inertia::render(\"{name}\", ())\n}}\n"
            ),
        ),
        "middleware" => (
            "server/middleware",
            format!(
                "use laravel::http::{{middleware, Next}};\nuse laravel::prelude::*;\n\n#[middleware]\npub async fn {module}(request: Request, next: Next) -> Response {{\n    next.run(request).await\n}}\n"
            ),
        ),
        "listener" => (
            "server/listeners",
            format!(
                "// Connect this listener to an event before registering it.\npub async fn {module}() {{}}\n"
            ),
        ),
        _ => return Err(format!("Unknown generator `{kind}`").into()),
    };
    let path = Path::new(directory).join(format!("{module}.rs"));
    if path.exists() {
        return Err(format!("{} already exists", path.display()).into());
    }
    fs::write(&path, source)?;

    let module_file = Path::new(directory).join("mod.rs");
    let mut module_source = fs::read_to_string(&module_file)?;
    let declaration = format!("pub mod {module};");
    if !module_source.lines().any(|line| line.trim() == declaration) {
        module_source.push_str(&format!("\n{declaration}\n"));
        fs::write(module_file, module_source)?;
    }
    println!("Created {}", path.display());
    Ok(())
}

fn snake_case(name: &str) -> String {
    let mut result = String::new();
    for (index, character) in name.chars().enumerate() {
        if character.is_ascii_uppercase() && index > 0 {
            result.push('_');
        }
        result.push(character.to_ascii_lowercase());
    }
    result
}

fn forward_command(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    if args[0] == "dev" {
        let status = std::process::Command::new("node")
            .arg(".laravel/cli/artisan.js")
            .arg("dev")
            .status()?;
        if !status.success() {
            return Err("Development processes exited with an error".into());
        }
        return Ok(());
    }
    let status = std::process::Command::new("cargo")
        .args(["run", "--bin", "server", "--"])
        .args(&args[1..])
        .status()?;
    if !status.success() {
        return Err("Laravel Rust command failed".into());
    }
    Ok(())
}

fn print_help() {
    println!(
        "Laravel Rust Davingm\n\nUsage:\n  artisan new <directory>\n  artisan make <model|handler|middleware|listener> <Name>\n  artisan dev\n  artisan migrate [options]\n  artisan route:list\n  artisan list\n  artisan --version"
    );
}
