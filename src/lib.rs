//! Project generator and developer CLI for the Davingm Laravel Rust skeleton.

use std::fs;
use std::path::PathBuf;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

pub mod plugins;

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
        ".laravel/cli/artisan.js",
        include_str!("../packages/cli/dist/artisan.js"),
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

pub fn create_project(destination: &str) -> Result<(), Box<dyn std::error::Error>> {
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
    let mut scaffold_lock = format!("framework\t{VERSION}\n");

    for (relative, contents) in FILES {
        let file = path.join(relative);
        if let Some(parent) = file.parent() {
            fs::create_dir_all(parent)?;
        }
        let contents = if *relative == ".laravel/cli/artisan.js" {
            (*contents).to_owned()
        } else {
            contents.replace("__PROJECT_NAME__", &project_name)
        };
        fs::write(file, &contents)?;
        scaffold_lock.push_str(&format!(
            "file\t{relative}\t{:016x}\n",
            scaffold_hash(&contents)
        ));
    }
    fs::copy(path.join(".env.example"), path.join(".env"))?;
    fs::write(path.join(".laravel/scaffold.lock"), scaffold_lock)?;

    println!("Created Laravel Rust app at {}", path.display());
    Ok(())
}

fn scaffold_hash(contents: &str) -> u64 {
    contents.bytes().fold(0xcbf29ce484222325, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3)
    })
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
