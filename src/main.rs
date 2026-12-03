use std::env;
use std::fs;
use std::path::{Path, PathBuf};

const FILES: &[(&str, &str)] = &[
    (
        ".cargo/config.toml",
        include_str!("../templates/project/.cargo/config.toml"),
    ),
    (
        ".env.example",
        include_str!("../templates/project/.env.example"),
    ),
    (
        ".gitignore",
        include_str!("../templates/project/.gitignore"),
    ),
    ("LICENSE", include_str!("../templates/project/LICENSE")),
    (
        "Cargo.toml",
        include_str!("../templates/project/Cargo.toml.template"),
    ),
    ("build.rs", include_str!("../templates/project/build.rs")),
    (
        "package.json",
        include_str!("../templates/project/package.json"),
    ),
    (
        "vite.config.ts",
        include_str!("../templates/project/vite.config.ts"),
    ),
    (
        "tsconfig.json",
        include_str!("../templates/project/tsconfig.json"),
    ),
    ("artisan", include_str!("../templates/project/artisan")),
    (
        "artisan.cmd",
        include_str!("../templates/project/artisan.cmd"),
    ),
    (
        ".laravel/artisan.mjs",
        include_str!("../templates/project/.laravel/artisan.mjs"),
    ),
    (".laravel/cache/.gitkeep", ""),
    (
        "server/lib.rs",
        include_str!("../templates/project/server/lib.rs"),
    ),
    (
        "server/main.rs",
        include_str!("../templates/project/server/main.rs"),
    ),
    (
        "server/app.rs",
        include_str!("../templates/project/server/app.rs"),
    ),
    (
        "server/testing.rs",
        include_str!("../templates/project/server/testing.rs"),
    ),
    (
        "server/database/migrations/0001_01_01_000000_create_users_table.rs",
        include_str!(
            "../templates/project/server/database/migrations/0001_01_01_000000_create_users_table.rs"
        ),
    ),
    (
        "server/config/mod.rs",
        include_str!("../templates/project/server/config/mod.rs"),
    ),
    (
        "server/console/mod.rs",
        include_str!("../templates/project/server/console/mod.rs"),
    ),
    (
        "server/handlers/mod.rs",
        include_str!("../templates/project/server/handlers/mod.rs"),
    ),
    (
        "server/handlers/home.rs",
        include_str!("../templates/project/server/handlers/home.rs"),
    ),
    (
        "server/middleware/mod.rs",
        include_str!("../templates/project/server/middleware/mod.rs"),
    ),
    (
        "server/middleware/inertia.rs",
        include_str!("../templates/project/server/middleware/inertia.rs"),
    ),
    (
        "server/listeners/mod.rs",
        include_str!("../templates/project/server/listeners/mod.rs"),
    ),
    (
        "server/models/mod.rs",
        include_str!("../templates/project/server/models/mod.rs"),
    ),
    (
        "server/routes/mod.rs",
        include_str!("../templates/project/server/routes/mod.rs"),
    ),
    (
        "server/routes/web.rs",
        include_str!("../templates/project/server/routes/web.rs"),
    ),
    (
        "app/app.tsx",
        include_str!("../templates/project/app/app.tsx"),
    ),
    (
        "app/pages/Home.tsx",
        include_str!("../templates/project/app/pages/Home.tsx"),
    ),
    (
        "app/styles/app.css",
        include_str!("../templates/project/app/styles/app.css"),
    ),
    (
        "app/views/app.html",
        include_str!("../templates/project/app/views/app.html"),
    ),
    ("storage/app/.gitkeep", ""),
    ("storage/logs/.gitkeep", ""),
    ("public/.gitkeep", ""),
    ("tests/.gitkeep", ""),
    ("README.md", include_str!("../templates/project/README.md")),
];

fn main() {
    if let Err(error) = run(env::args().skip(1).collect()) {
        eprintln!("Error: {error}");
        std::process::exit(1);
    }
}

fn run(args: Vec<String>) -> Result<(), Box<dyn std::error::Error>> {
    match args.first().map(String::as_str) {
        Some("new") => create_project(args.get(1).ok_or("Usage: artisan new <directory>")?),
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

fn create_project(destination: &str) -> Result<(), Box<dyn std::error::Error>> {
    let path = PathBuf::from(destination);
    if path.exists() && fs::read_dir(&path)?.next().is_some() {
        return Err(format!("{} already exists and is not empty", path.display()).into());
    }
    fs::create_dir_all(&path)?;
    let project_name = package_name(
        path.file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("app"),
    );

    for (relative, contents) in FILES {
        let file = path.join(relative);
        if let Some(parent) = file.parent() {
            fs::create_dir_all(parent)?;
        }
        let contents = contents.replace("__PROJECT_NAME__", &project_name);
        fs::write(file, contents)?;
    }
    fs::copy(path.join(".env.example"), path.join(".env"))?;

    println!("Created Laravel Rust app at {}", path.display());
    println!(
        "Next: cd {} && npm install && artisan key:generate && artisan dev",
        path.display()
    );
    Ok(())
}

fn package_name(name: &str) -> String {
    let normalized = name
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() {
                character.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect::<String>();
    let normalized = normalized.trim_matches('-');
    if normalized.is_empty() {
        "app".to_owned()
    } else {
        normalized.to_owned()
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
            .arg(".laravel/artisan.mjs")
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
