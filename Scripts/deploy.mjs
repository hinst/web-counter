//@ts-check
// Build the web-counter Docker image (the jar is built inside Docker via
// Maven) and push it to the local registry on the Orange Pi.

import { spawnSync } from 'node:child_process';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const scriptsRoot = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(scriptsRoot, '..');

// Local Docker registry on the Orange Pi
const registry = '192.168.178.29:5000';
const image = `${registry}/hinst/web-counter`;

/**
	@param {string} command
	@param {string[]} [args]
	@param {string} [cwd]
*/
function exec(command, args = [], cwd = repoRoot) {
	console.log([command, ...args].join(' '));
	const result = spawnSync(command, args, { stdio: 'inherit', cwd });
	if (result.error) throw result.error;
	if (result.status !== 0)
		throw new Error(`Command failed with exit code ${result.status}: ${command}`);
}

// Register qemu handlers so the arm64 RUN steps work on this x86 machine
exec('docker', ['run', '--rm', '--privileged', 'multiarch/qemu-user-static', '--reset', '-p', 'yes']);

exec('docker', ['build', '-t', image, '--progress=plain', '--platform=linux/arm64', '-f', 'Docker/Dockerfile', '.']);
exec('docker', ['push', image]);
