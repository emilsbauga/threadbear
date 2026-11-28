import { after, before, test } from 'node:test';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import crypto from 'node:crypto';

const repo = path.resolve(import.meta.dirname, '../../..');
const guard = path.join(repo, 'shared/test-support/contacts-sandbox.c');
const header = path.join(repo, 'shared/test-support/contacts-sandbox.h');
const mac = process.platform === 'darwin';
const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'tb-native-sandbox-'));
const probe = path.join(dir, 'probe');

before(() => {
  if (!mac) return;
  const source = path.join(dir, 'probe.c');
  fs.writeFileSync(source, `
#include <errno.h>
#include <fcntl.h>
#include <stdio.h>
#include <string.h>
#include <unistd.h>
#include <sys/wait.h>
#include <mach/mach.h>
#include <servers/bootstrap.h>
#include ${JSON.stringify(header)}
int main(int argc, char **argv) {
  if (argc != 3 && argc != 4) return 64;
  if (argc == 4 && strcmp(argv[3], "guard") == 0 && TBInstallContactsTestSandbox() != 0) return 86;
  if (strcmp(argv[1], "verify") == 0) {
    if (!TBContactsTestSandboxInstalled() || TBInstallContactsTestSandbox() != 0) return 2;
    puts("installed"); return 0;
  }
  if (strcmp(argv[1], "child") == 0) {
    pid_t child = fork();
    if (child < 0) return 2;
    if (child == 0) { execl(argv[0], argv[0], "read", argv[2], (char *)NULL); _exit(3); }
    int status;
    if (waitpid(child, &status, 0) < 0) return 3;
    return WIFEXITED(status) ? WEXITSTATUS(status) : 4;
  }
  if (strcmp(argv[1], "read") == 0 || strcmp(argv[1], "write") == 0) {
    int fd = open(argv[2], strcmp(argv[1], "write") == 0 ? O_WRONLY : O_RDONLY);
    if (fd < 0) { printf("refused:%d\\n", errno); return 1; }
    close(fd); puts("readable"); return 0;
  }
  mach_port_t port = MACH_PORT_NULL;
  kern_return_t result = bootstrap_look_up(bootstrap_port, argv[2], &port);
  if (result == KERN_SUCCESS) mach_port_deallocate(mach_task_self(), port);
  puts(result == BOOTSTRAP_NOT_PRIVILEGED ? "denied" : result == BOOTSTRAP_UNKNOWN_SERVICE ? "unknown" : "other");
  return 0;
}
`);
  const built = spawnSync('bash', [path.join(repo, 'scripts/one-build.sh'), '/usr/bin/clang', '-Wall', '-Wextra', '-Werror', source, guard, '-o', probe], { encoding: 'utf8', timeout: 60_000 });
  assert.equal(built.status, 0, built.stdout + built.stderr);
});

after(() => fs.rmSync(dir, { recursive: true, force: true }));

function guarded(args: string[]) {
  return spawnSync(probe, [...args, 'guard'], { encoding: 'utf8', timeout: 20_000 });
}

test('the shared native test guard installs successfully and tolerates a repeated install', { skip: !mac }, () => {
  const result = guarded(['verify', 'unused']);
  assert.equal(result.status, 0, result.stdout + result.stderr);
  assert.equal(result.stdout.trim(), 'installed');
});

test('macOS native tests cannot read or write synthetic Contacts stores, including through aliases', { skip: !mac }, () => {
  const library = path.join(dir, 'user', 'Library');
  for (const relative of ['Application Support/AddressBook', 'Containers/com.apple.AddressBook', 'Containers/com.apple.Contacts', 'Group Containers/group.com.apple.contacts', 'Group Containers/group.com.apple.AddressBook']) {
    const file = path.join(library, relative, 'synthetic.txt');
    fs.mkdirSync(path.dirname(file), { recursive: true });
    fs.writeFileSync(file, 'only a synthetic fixture');
    const plain = spawnSync(probe, ['read', file], { encoding: 'utf8' });
    assert.equal(plain.status, 0, plain.stdout + plain.stderr);
    const blocked = guarded(['read', file]);
    assert.equal(blocked.status, 1, `${relative}: ${blocked.stdout}${blocked.stderr}`);
    assert.match(blocked.stdout, /^refused:(1|13)\s*$/);
    assert.equal(guarded(['write', file]).status, 1, 'Contacts write access is denied too');
    const alias = path.join(dir, crypto.randomUUID());
    fs.symlinkSync(file, alias);
    assert.equal(guarded(['read', alias]).status, 1, 'a link does not bypass the policy');
  }
  const ordinary = path.join(dir, 'ordinary.txt');
  fs.writeFileSync(ordinary, 'allowed fixture');
  assert.equal(guarded(['read', ordinary]).status, 0, 'ordinary project/test files remain available');
});

test('macOS native tests are denied Contacts service lookups without contacting a real Contacts service', { skip: !mac }, () => {
  for (const prefix of ['com.apple.contactsd', 'com.apple.contacts', 'com.apple.AddressBook']) {
    const name = `${prefix}.threadbear-synthetic-${crypto.randomUUID()}`;
    const plain = spawnSync(probe, ['lookup', name], { encoding: 'utf8' });
    assert.equal(plain.status, 0, plain.stdout + plain.stderr);
    assert.equal(plain.stdout.trim(), 'unknown', 'the synthetic service does not exist');
    const blocked = guarded(['lookup', name]);
    assert.equal(blocked.status, 0, blocked.stdout + blocked.stderr);
    assert.equal(blocked.stdout.trim(), 'denied', 'the kernel refuses the lookup before any Contacts service can answer');
  }
});

test('native worker children inherit the Contacts denial without reinstalling the sandbox', { skip: !mac }, () => {
  const file = path.join(dir, 'child/Library/Application Support/AddressBook/synthetic.txt');
  fs.mkdirSync(path.dirname(file), { recursive: true });
  fs.writeFileSync(file, 'synthetic fixture');
  assert.equal(spawnSync(probe, ['child', file]).status, 0);
  assert.equal(guarded(['child', file]).status, 1);
});
