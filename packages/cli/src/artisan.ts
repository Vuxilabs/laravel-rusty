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

const frameworkRoot = resolve(dirname(fileURLToPath(import.meta.url)), '../../..');
const cliVersion = readCliVersion(projectRoot);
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
    console.log(`Laravel Rust Artisan CLI ${cliVersion}`);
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

async function latestCrateVersion(name: string): Promise<string> {
    const response = await fetch(`https://crates.io/api/v1/crates/${name}`, {
        headers: { 'user-agent': 'laravel-rusty-cli' },
    });
    if (!response.ok) throw new Error(`Could not query crates.io (${response.status}).`);
    const payload = await response.json() as { crate?: { max_stable_version?: string } };
    const version = payload.crate?.max_stable_version;
    if (!version) throw new Error(`crates.io did not return a stable version for ${name}.`);
    return version;
}

function versionParts(version: string): number[] {
    const parts = version.replace(/^v/, '').split('.').map(Number);
    if (parts.length < 3 || parts.some((part) => !Number.isFinite(part))) {
        throw new Error(`Invalid semantic version: ${version}`);
    }
    return parts;
}

function compareVersions(left: string, right: string): number {
    const a = versionParts(left);
    const b = versionParts(right);
    for (let index = 0; index < 3; index += 1) {
        if (a[index] !== b[index]) return a[index] > b[index] ? 1 : -1;
    }
    return 0;
}

function currentRuntime(project: string): { requirement: string; locked: string } {
    const manifest = readFileSync(resolve(project, 'Cargo.toml'), 'utf8');
    const dependency = manifest.match(/^\s*laravel-rust\s*=\s*\{\s*version\s*=\s*"([^"]+)"/m);
    if (!dependency) throw new Error('Cargo.toml has no laravel-rust dependency.');
    const lock = readFileSync(resolve(project, 'Cargo.lock'), 'utf8');
    const lockedPackage = lock.match(/\[\[package\]\]\s*\nname\s*=\s*"laravel-rust"\s*\nversion\s*=\s*"([^"]+)"/);
    if (!lockedPackage) throw new Error('Cargo.lock has no resolved laravel-rust version.');
    return { requirement: dependency[1], locked: lockedPackage[1] };
}

function printUpdateStatus(requirement: string, locked: string, latest: string): void {
    const red = '\u001b[31m';
    const green = '\u001b[32m';
    const reset = '\u001b[0m';
    const updateAvailable = compareVersions(latest, locked) > 0;
    console.log(`Laravel Rust OG runtime`);
    console.log(`  manifest requirement: ${requirement}`);
    console.log(`  lockfile current:     ${updateAvailable ? red : green}${locked}${reset}`);
    console.log(`  crates.io latest:     ${green}${latest}${reset}`);
}

async function updateRuntime(project: string, checkOnly: boolean): Promise<void> {
    const latest = await latestCrateVersion('laravel-rust');
    const current = currentRuntime(project);
    printUpdateStatus(current.requirement, current.locked, latest);
    const requirementBehind = compareVersions(latest, current.requirement) > 0;
    const lockBehind = compareVersions(latest, current.locked) > 0;
    if (checkOnly) {
        console.log(requirementBehind || lockBehind ? 'Update available. Run `artisan update`.' : 'Laravel Rust is up to date.');
        return;
    }
    if (!requirementBehind && !lockBehind) {
        console.log('Laravel Rust is already up to date.');
        return;
    }
    if (!await askYesNo(`Update laravel-rust to ${latest}? [y/N] `, false)) return;

    const manifestPath = resolve(project, 'Cargo.toml');
    const lockPath = resolve(project, 'Cargo.lock');
    const oldManifest = readFileSync(manifestPath);
    const oldLock = readFileSync(lockPath);
    const manifest = oldManifest.toString('utf8').replace(
        /(^\s*laravel-rust\s*=\s*\{\s*version\s*=\s*")[^"]+("\s*,)/m,
        `$1${latest}$2`,
    );
    writeFileSync(manifestPath, manifest);
    try {
        if (!runSync('cargo', ['update', '-p', 'laravel-rust'], project)) {
            throw new Error('Cargo could not resolve the requested runtime version.');
        }
        if (!runSync('cargo', ['check', '--locked'], project)) {
            throw new Error('The project does not compile with the new runtime. Fix compatibility errors and retry.');
        }
        console.log(`Updated Laravel Rust to ${latest}.`);
    } catch (error) {
        writeFileSync(manifestPath, oldManifest);
        writeFileSync(lockPath, oldLock);
        throw error;
    }
}

async function selfUpdate(): Promise<void> {
    const latest = await latestCrateVersion('laravel-rusty');
    console.log(`Updating laravel-rusty CLI and templates to ${latest}...`);
    const workspace = mkdtempSync(join(tmpdir(), 'laravel-rusty-self-update-'));
    try {
        mkdirSync(join(workspace, 'src'), { recursive: true });
        writeFileSync(join(workspace, 'src/main.rs'), 'fn main() {}\n');
        writeFileSync(join(workspace, 'Cargo.toml'), [
            '[package]',
            'name = "laravel-rusty-update-check"',
            'version = "0.1.0"',
            'edition = "2024"',
            '',
            '[dependencies]',
            `laravel-rusty = { version = "=${latest}" }`,
            '',
        ].join('\n'));
        if (!runSync('cargo', ['fetch', '--manifest-path', join(workspace, 'Cargo.toml')], workspace)) {
            throw new Error('Cargo could not download the selected framework release.');
        }
        if (!runSync('cargo', ['install', 'laravel-rusty', '--version', latest, '--locked', '--force'], workspace)) {
            throw new Error('Cargo could not install the selected framework release.');
        }
        const metadata = spawnSync('cargo', ['metadata', '--format-version', '1', '--manifest-path', join(workspace, 'Cargo.toml')], {
            cwd: workspace,
            encoding: 'utf8',
        });
        if (metadata.status !== 0) throw new Error('Could not locate the downloaded framework templates.');
        const packages = JSON.parse(metadata.stdout).packages as Array<{ name: string; version: string; manifest_path: string }>;
        const framework = packages.find((item) => item.name === 'laravel-rusty' && item.version === latest);
        if (!framework) throw new Error('The downloaded framework source was not found in Cargo metadata.');
        const latestSource = dirname(framework.manifest_path);
        if (!runSync('npm', ['link', '--force'], resolve(latestSource, 'packages/cli'))) {
            throw new Error('Framework installed, but its TypeScript artisan launcher could not be linked globally.');
        }
        console.log(`laravel-rusty ${latest} is installed. Open a new terminal if it still resolves an older artisan command.`);
    } finally {
        rmSync(workspace, { recursive: true, force: true });
    }
}

function runSync(command: string, args: string[], cwd: string): boolean {
    const executable = process.platform === 'win32' && command === 'npm' ? 'npm.cmd' : command;
    return spawnSync(executable, args, {
        cwd,
        stdio: 'inherit',
        shell: process.platform === 'win32' && command === 'npm',
    }).status === 0;
}

function askYesNo(question: string, defaultYes: boolean): Promise<boolean> {
    return new Promise((resolveAnswer) => {
        process.stdout.write(question);
        process.stdin.resume();
        process.stdin.setEncoding('utf8');
        process.stdin.once('data', (answer: string) => {
            process.stdin.pause();
            const value = answer.trim().toLowerCase();
            resolveAnswer(value === 'y' || value === 'yes' || (!value && defaultYes));
        });
    });
}

function reportCommandError(error: unknown): void {
    console.error(`artisan: ${error instanceof Error ? error.message : String(error)}`);
    process.exitCode = 1;
}

function readCliVersion(project: string): string {
    const frameworkManifest = resolve(frameworkRoot, 'Cargo.toml');
    if (existsSync(frameworkManifest)) {
        const version = readFileSync(frameworkManifest, 'utf8').match(/^\s*version\s*=\s*"([^"]+)"/m)?.[1];
        if (version) return version;
    }
    const scaffoldLock = resolve(project, '.laravel/scaffold.lock');
    if (existsSync(scaffoldLock)) {
        const version = readFileSync(scaffoldLock, 'utf8').match(/^framework\t([^\r\n]+)/m)?.[1];
        if (version) return version;
    }
    return 'unknown';
}

type ScaffoldFile = { contents: string; hash: string };

function scaffoldHash(contents: string): string {
    let hash = 0xcbf29ce484222325n;
    for (const byte of Buffer.from(contents, 'utf8')) {
        hash = BigInt.asUintN(64, (hash ^ BigInt(byte)) * 0x100000001b3n);
    }
    return hash.toString(16).padStart(16, '0');
}

function currentPackageName(project: string): string {
    const manifest = readFileSync(resolve(project, 'Cargo.toml'), 'utf8');
    const match = manifest.match(/^\s*name\s*=\s*"([^"]+)"/m);
    if (!match) throw new Error('Could not read the Rust package name from Cargo.toml.');
    return match[1];
}

function gatherScaffoldFiles(project: string): Map<string, ScaffoldFile> {
    const templatesRoot = resolve(frameworkRoot, 'templates/project');
    if (!existsSync(templatesRoot)) {
        throw new Error('Scaffold templates are not bundled with this Artisan CLI. Run `artisan self-update` and retry.');
    }
    const packageName = currentPackageName(project);
    const files = new Map<string, ScaffoldFile>();
    const walk = (directory: string): void => {
        for (const entry of readdirSync(directory, { withFileTypes: true })) {
            const absolute = join(directory, entry.name);
            if (entry.isDirectory()) {
                walk(absolute);
                continue;
            }
            const relativePath = relative(templatesRoot, absolute).replaceAll('\\', '/');
            const target = relativePath === 'Cargo.toml.template' ? 'Cargo.toml' : relativePath;
            const contents = readFileSync(absolute, 'utf8').replaceAll('__PROJECT_NAME__', packageName);
            files.set(target, { contents, hash: scaffoldHash(contents) });
        }
    };
    walk(templatesRoot);
    const cliPath = resolve(frameworkRoot, 'packages/cli/dist/artisan.js');
    const cliContents = readFileSync(cliPath, 'utf8');
    files.set('.laravel/cli/artisan.js', { contents: cliContents, hash: scaffoldHash(cliContents) });
    for (const path of ['.laravel/cache/.gitkeep', 'storage/app/.gitkeep', 'storage/logs/.gitkeep', 'public/.gitkeep', 'tests/.gitkeep']) {
        files.set(path, { contents: '', hash: scaffoldHash('') });
    }
    return files;
}

function readScaffoldBaseline(project: string): { version: string; files: Map<string, string> } {
    const lockPath = resolve(project, '.laravel/scaffold.lock');
    const files = new Map<string, string>();
    if (!existsSync(lockPath)) return { version: 'unknown', files };
    let version = 'unknown';
    for (const line of readFileSync(lockPath, 'utf8').split(/\r?\n/)) {
        const [kind, path, hash] = line.split('\t');
        if (kind === 'framework') version = path ?? 'unknown';
        if (kind === 'file' && path && hash) files.set(path, hash);
    }
    return { version, files };
}

async function upgradeScaffold(project: string, dryRun: boolean): Promise<void> {
    const sourceVersionMatch = readFileSync(resolve(frameworkRoot, 'Cargo.toml'), 'utf8').match(/^\s*version\s*=\s*"([^"]+)"/m);
    const sourceVersion = sourceVersionMatch?.[1] ?? '0.0.0';
    let latestFramework = sourceVersion;
    try {
        latestFramework = await latestCrateVersion('laravel-rusty');
    } catch {
        console.log('Could not reach crates.io; using the scaffold bundled with this CLI.');
    }
    const latestFiles = gatherScaffoldFiles(project);
    const baseline = readScaffoldBaseline(project);
    const changes: Array<{ path: string; file: ScaffoldFile; backup?: string }> = [];
    const conflicts: string[] = [];

    console.log(`Scaffold baseline: ${baseline.version}; templates in this CLI: ${sourceVersion}; crates.io latest: ${latestFramework}`);
    if (compareVersions(sourceVersion, latestFramework) < 0) {
        console.log('This CLI is older than the latest published framework. Run `artisan self-update` before upgrading scaffold files.');
    }

    for (const [path, file] of latestFiles) {
        const destination = resolve(project, path);
        const exists = existsSync(destination);
        const currentHash = exists ? scaffoldHash(readFileSync(destination, 'utf8')) : undefined;
        const oldHash = baseline.files.get(path);
        if (currentHash === file.hash) continue;
        if (!exists && !oldHash) {
            changes.push({ path, file });
            console.log(`  create ${path}`);
            continue;
        }
        if (oldHash && currentHash === oldHash) {
            changes.push({ path, file });
            console.log(`  update ${path}`);
            continue;
        }
        conflicts.push(path);
        console.log(`  conflict ${path} (local file differs from its scaffold baseline)`);
    }

    for (const path of baseline.files.keys()) {
        if (!latestFiles.has(path) && existsSync(resolve(project, path))) {
            console.log(`  keep obsolete managed file ${path}`);
        }
    }

    if (dryRun) {
        console.log(`Dry run: ${changes.length} safe change(s), ${conflicts.length} conflict(s); no project files changed.`);
        return;
    }
    if (conflicts.length) {
        throw new Error(`Scaffold upgrade stopped because ${conflicts.length} file(s) have local edits. Review the conflicts above first.`);
    }

    const backupRoot = resolve(project, `.laravel/backups/scaffold-${Date.now()}`);
    for (const change of changes) {
        const destination = resolve(project, change.path);
        mkdirSync(dirname(destination), { recursive: true });
        if (existsSync(destination)) {
            const backup = resolve(backupRoot, change.path);
            mkdirSync(dirname(backup), { recursive: true });
            copyFileSync(destination, backup);
        }
        writeFileSync(destination, change.file.contents);
    }
    const lockLines = [`framework\t${sourceVersion}`];
    for (const [path, file] of latestFiles) lockLines.push(`file\t${path}\t${file.hash}`);
    for (const path of baseline.files.keys()) {
        if (!latestFiles.has(path)) lockLines.push(`file\t${path}\t${baseline.files.get(path)}`);
    }
    mkdirSync(resolve(project, '.laravel'), { recursive: true });
    writeFileSync(resolve(project, '.laravel/scaffold.lock'), `${lockLines.join('\n')}\n`);
    console.log(`Scaffold updated. Backups of changed files are in ${backupRoot}.`);
}
