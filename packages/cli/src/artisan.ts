#!/usr/bin/env node

import { spawn, spawnSync } from 'node:child_process';
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join, relative, resolve } from 'node:path';
import { tmpdir } from 'node:os';
import { fileURLToPath } from 'node:url';

function findProjectRoot(startDirectory: string): string | undefined {
    let directory = resolve(startDirectory);

    while (true) {
        if (
            existsSync(resolve(directory, 'Cargo.toml'))
            && existsSync(resolve(directory, 'server', 'main.rs'))
            && existsSync(resolve(directory, '.laravel', 'cli', 'artisan.js'))
        ) {
            return directory;
        }

        const parent = dirname(directory);
        if (parent === directory) return undefined;
        directory = parent;
    }
}

function gitBashPathToWindows(path: string): string | undefined {
    const msysPath = path.match(/^\/([a-z])\/(.*)$/i);
    if (msysPath) return `${msysPath[1].toUpperCase()}:\\${msysPath[2].replaceAll('/', '\\')}`;

    const cygwinPath = path.match(/^\/cygdrive\/([a-z])\/(.*)$/i);
    if (cygwinPath) return `${cygwinPath[1].toUpperCase()}:\\${cygwinPath[2].replaceAll('/', '\\')}`;

    return undefined;
}

const shellWorkingDirectory = process.env.PWD
    ? gitBashPathToWindows(process.env.PWD)
    : undefined;
const projectRoot = [
    process.env.LARAVEL_RUST_PROJECT_ROOT,
    shellWorkingDirectory,
    process.cwd(),
]
    .filter((directory): directory is string => Boolean(directory))
    .map(findProjectRoot)
    .find((directory): directory is string => Boolean(directory));

if (!projectRoot) {
    console.error('artisan: no Laravel Rust project found in this directory or its parents.');
    process.exit(1);
}

const args = process.argv.slice(2);
if (args[0] === 'update') {
    void updateRuntime(projectRoot, args.includes('--check')).catch(reportCommandError);
} else if (args[0] === 'self-update') {
    void selfUpdate().catch(reportCommandError);
} else if (args[0] === 'upgrade') {
    if (!args.includes('--scaffold')) {
        console.error('Usage: artisan upgrade --scaffold [--dry-run]');
        process.exitCode = 2;
    } else {
        void upgradeScaffold(projectRoot, args.includes('--dry-run')).catch(reportCommandError);
    }
} else {
if (args[0] === '-v' || args[0] === '--version') {
    console.log('Laravel Rust Artisan CLI 0.1.0');
    process.exit(0);
}

if (args[0] === 'dev') {
    const rust = spawn('cargo', ['run', '--bin', 'server'], {
        cwd: projectRoot,
        env: process.env,
        stdio: 'inherit',
    });
    const vite = spawn('npm run dev', {
        cwd: projectRoot,
        env: process.env,
        stdio: 'inherit',
        shell: true,
    });

    let stopping = false;
    const stop = (signal: NodeJS.Signals = 'SIGTERM') => {
        if (stopping) return;
        stopping = true;
        rust.kill(signal);
        vite.kill(signal);
    };

    process.on('SIGINT', () => stop('SIGINT'));
    process.on('SIGTERM', () => stop('SIGTERM'));
    rust.on('error', reportSpawnError);
    vite.on('error', reportSpawnError);
    rust.on('exit', (code) => finish(code));
    vite.on('exit', (code) => finish(code));

    function finish(code: number | null): void {
        if (!stopping && code !== 0) process.exitCode = code ?? 1;
        stop();
    }
} else {
    const child = spawn('cargo', ['run', '--bin', 'server', '--', ...args], {
        cwd: projectRoot,
        env: process.env,
        stdio: 'inherit',
    });
    child.on('error', reportSpawnError);
    child.on('exit', (code, signal) => {
        process.exitCode = code ?? (signal === 'SIGINT' ? 130 : 1);
    });
}

function reportSpawnError(error: Error): void {
    console.error(`artisan: failed to start a project process: ${error.message}`);
    process.exitCode = 1;
}
}
