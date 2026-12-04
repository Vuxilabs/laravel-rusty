#!/usr/bin/env node

import { spawn } from 'node:child_process';
import { existsSync } from 'node:fs';
import { dirname, resolve } from 'node:path';

function findProjectRoot(startDirectory: string): string | undefined {
    let directory = resolve(startDirectory);

    while (true) {
        if (
            existsSync(resolve(directory, 'Cargo.toml'))
            && existsSync(resolve(directory, 'server', 'lib.rs'))
            && existsSync(resolve(directory, '.laravel', 'artisan.mjs'))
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

const runtimeCli = resolve(projectRoot, '.laravel', 'artisan.mjs');
const child = spawn(process.execPath, [runtimeCli, ...args], {
    cwd: projectRoot,
    env: process.env,
    stdio: 'inherit',
});

child.on('error', (error) => {
    console.error(`artisan: unable to start the project CLI: ${error.message}`);
    process.exitCode = 1;
});
child.on('exit', (code, signal) => {
    process.exitCode = code ?? (signal === 'SIGINT' ? 130 : 1);
});
