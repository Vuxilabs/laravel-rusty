# __PROJECT_NAME__

A minimal Laravel Rust application using the Davingm directory layout.

## Start developing

```sh
npm install
artisan key:generate
artisan dev
```

On Windows, run `artisan.cmd key:generate` and `artisan.cmd dev`.

Backend code lives in `server/`, frontend pages and styles in `app/`, public files in `public/`, generated files and logs in `storage/`, and CLI state in `.laravel/`. `artisan migrate` and other Laravel commands are forwarded to the Laravel Rust application binary.
