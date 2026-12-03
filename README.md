# Laravel Rust Davingm

An MIT-licensed project generator for a small, Laravel-style Rust application layout. It uses Laravel Rust as its backend runtime and keeps application backend code in `server/` and frontend code in `app/`.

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
