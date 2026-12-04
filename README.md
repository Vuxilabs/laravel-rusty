# Laravel Rust Davingm

An MIT-licensed project generator for a small, Laravel-style Rust application layout. It uses Laravel Rust as its backend runtime and keeps application backend code in `server/` and frontend code in `app/`.

## Test the package locally

Before publishing a new framework version, install the current workspace version into `playground/`:

```sh
cargo run --bin local -- install my-app
```

This creates `playground/my-app`, installs npm dependencies, builds the Rust app, generates its app key, runs the first database migration, and links the TypeScript Artisan CLI globally through npm. The CLI finds the nearest Rust project and forwards commands to its Rust server binary. After the first use, install the `local` command from this repository with `cargo install --path .`.

Start the app with `cd playground/my-app && artisan dev`. Local project management commands are `local list`, `local remove my-app`, and `local remove cleanup`. Removal asks first; add `--force` to skip confirmation. Use `local install my-app --force` to replace an existing project.

## Create an application

```sh
cargo install laravel-rust-davingm
artisan new my-app
cd my-app
npm install
artisan key:generate
artisan dev
```

On Windows, use `artisan.cmd` for the generated project commands.

The generated project maps Cargo's library and binary paths to `server/lib.rs` and `server/main.rs`. Laravel's native console commands remain available through `artisan`, while `.laravel/` stores CLI and frontend cache data. Custom Laravel console command definitions belong in `server/console/`.
