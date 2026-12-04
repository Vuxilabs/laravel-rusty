#!/usr/bin/env node

import { spawn } from 'node:child_process';
import { existsSync } from 'node:fs';
import { dirname, resolve } from 'node:path';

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

const projectRoot = findProjectRoot(process.cwd());

if (!projectRoot) {
    console.error('artisan: no Laravel Rust project found in this directory or its parents.');
    process.exit(1);
}

const args = process.argv.slice(2);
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
