import fs from 'node:fs';
import { spawn } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import path from 'node:path';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const command = process.argv[2] ?? 'help';

if (command === 'dev') {
    const children = [
        spawn('cargo', ['run', '--bin', 'server'], { cwd: root, stdio: 'inherit' }),
        spawn('npm', ['run', 'dev'], { cwd: root, stdio: 'inherit', shell: process.platform === 'win32' }),
    ];

    let stopping = false;
    const stop = () => {
        if (stopping) return;
        stopping = true;
        for (const child of children) child.kill('SIGTERM');
    };

    process.on('SIGINT', stop);
    process.on('SIGTERM', stop);
    for (const child of children) child.on('exit', (code) => {
        if (!stopping && code !== 0) process.exitCode = code ?? 1;
        stop();
    });
} else if (command === 'make') {
    make(process.argv.slice(3));
} else {
    const child = spawn('cargo', ['run', '--bin', 'server', '--', ...process.argv.slice(2)], {
        cwd: root,
        stdio: 'inherit',
    });
    child.on('exit', (code) => { process.exitCode = code ?? 1; });
}

function make([kind, name]) {
    if (!kind || !name || !/^[A-Za-z0-9_]+$/.test(name)) {
        console.error('Usage: artisan make <model|handler|middleware|listener> <Name>');
        process.exit(2);
    }

    const module = name.replace(/([a-z0-9])([A-Z])/g, '$1_$2').toLowerCase();
    const definitions = {
        model: ['server/models', `use laravel::model::model;\n\n#[model]\npub struct ${name} {\n    pub id: u64,\n}\n`],
        handler: ['server/handlers', `use laravel::inertia::{self, Page};\n\npub async fn show() -> Page {\n    inertia::render("${name}", ())\n}\n`],
        middleware: ['server/middleware', `use laravel::http::{middleware, Next};\nuse laravel::prelude::*;\n\n#[middleware]\npub async fn ${module}(request: Request, next: Next) -> Response {\n    next.run(request).await\n}\n`],
        listener: ['server/listeners', `pub async fn ${module}() {}\n`],
    };
    const definition = definitions[kind];
    if (!definition) {
        console.error(`Unknown generator: ${kind}`);
        process.exit(2);
    }

    const [directory, source] = definition;
    const target = path.join(root, directory, `${module}.rs`);
    if (fs.existsSync(target)) {
        console.error(`${target} already exists`);
        process.exit(1);
    }
    fs.writeFileSync(target, source);
    const moduleFile = path.join(root, directory, 'mod.rs');
    const declaration = `pub mod ${module};`;
    const contents = fs.readFileSync(moduleFile, 'utf8');
    if (!contents.split(/\r?\n/).some((line) => line.trim() === declaration)) {
        fs.appendFileSync(moduleFile, `\n${declaration}\n`);
    }
    console.log(`Created ${path.relative(root, target)}`);
}
