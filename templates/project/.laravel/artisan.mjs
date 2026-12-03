import { spawn } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import path from 'node:path';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const command = process.argv[2] ?? 'help';

if (command !== 'dev') {
    console.error('Supported local command: dev');
    process.exit(2);
}

const children = [
    spawn('cargo', ['run', '--bin', 'server'], { cwd: root, stdio: 'inherit', shell: process.platform === 'win32' }),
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
