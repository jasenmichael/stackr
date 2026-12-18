import assert from 'node:assert/strict';
import test from 'node:test';
import {
  changelogHasRelease,
  cmpSemver,
  commitBump,
  nextVersion,
  preferPreparedVersion,
  rewriteLockVersions,
  rewritePackageVersion,
  rewriteVersionFile,
  rewriteWorkspaceVersion,
  splitCommits,
  subjectBump,
  versionFileValue,
} from './version-bump.mjs';

test('subjectBump types', () => {
  assert.equal(subjectBump('fix: crash'), 'patch');
  assert.equal(subjectBump('perf(gui): draw less'), 'patch');
  assert.equal(subjectBump('feat: window'), 'minor');
  assert.equal(subjectBump('feat(gui)!: drop the old flag'), 'major');
  assert.equal(subjectBump('docs: readme'), 'none');
  assert.equal(subjectBump('* feat: window'), 'minor');
  assert.equal(subjectBump('- fix: crash'), 'patch');
});

test('commitBump scans body bullets and breaking footers', () => {
  assert.equal(commitBump('fix: crash\n\nBREAKING CHANGE: flag is gone\n'), 'major');
  assert.equal(
    commitBump('release v0.5.0 (#23)\n\n* fix(webui): bind\n* feat: window\n'),
    'minor',
  );
  assert.equal(commitBump('release v0.5.0 (#23)\n\n* docs: only\n* ci: hooks\n'), 'none');
  assert.equal(commitBump('chore: release v0.0.2'), 'none');
});

test('nextVersion highest bump once', () => {
  assert.equal(nextVersion('0.0.1', ['fix: a', 'feat: b', 'docs: c']), '0.1.0');
  assert.equal(nextVersion('0.0.1', ['fix: a']), '0.0.2');
  assert.equal(nextVersion('1.2.3', ['feat!: x']), '2.0.0');
  assert.equal(nextVersion('0.4.1', ['fix!: x']), '0.5.0');
  assert.equal(nextVersion('0.0.1', ['docs: x']), null);
});

test('preferPreparedVersion honors release.mjs major cut over 0.x auto minor', () => {
  assert.equal(cmpSemver('1.0.0', '0.7.0'), 1);
  assert.equal(changelogHasRelease('## [1.0.0] - 2026-12-16\n', '1.0.0'), true);
  assert.equal(changelogHasRelease('## [Unreleased]\n', '1.0.0'), false);
  assert.equal(
    preferPreparedVersion('0.6.2', '0.7.0', '1.0.0', '## [1.0.0] - 2026-12-16\n'),
    '1.0.0',
  );
  assert.equal(
    preferPreparedVersion('0.6.2', '0.7.0', '1.0.0', '## [Unreleased]\n'),
    '0.7.0',
  );
  assert.equal(
    preferPreparedVersion('0.6.2', '0.7.0', '0.6.2', '## [1.0.0] - 2026-12-16\n'),
    '0.7.0',
  );
});

test('splitCommits', () => {
  assert.deepEqual(splitCommits('\u{1e}feat: one\n\nbody\u{1e}\nfix: two\n'), [
    'feat: one\n\nbody',
    'fix: two',
  ]);
});

test('VERSION rewrite keeps comments', () => {
  assert.equal(versionFileValue('# c\n\n1.2.3\n'), '1.2.3');
  assert.equal(rewriteVersionFile('# note\n1.2.3\n', '9.9.9'), '# note\n9.9.9\n');
});

test('Cargo.toml and package.json rewriters', () => {
  const toml = `[workspace.package]
version = "0.4.2"

[workspace.dependencies]
stackr-core = { path = "stackr-core", version = "=0.4.2" }
anyhow = "1.0.105"
`;
  const out = rewriteWorkspaceVersion(toml, '0.5.0');
  assert.match(out, /version = "0\.5\.0"/);
  assert.match(out, /version = "=0\.5\.0"/);
  assert.match(out, /anyhow = "1\.0\.105"/);

  const pkg = '{\n  "name": "@jasenmichael/stackr",\n  "version": "0.4.2"\n}\n';
  assert.match(rewritePackageVersion(pkg, '0.5.0'), /"version": "0\.5\.0"/);
});

test('Cargo.lock rewriters', () => {
  const lock = `[[package]]
name = "stackr-cli"
version = "0.4.2"

[[package]]
name = "stackr-core"
version = "0.4.2"

[[package]]
name = "stackr-gui"
version = "0.4.2"

[[package]]
name = "stackr-mcp"
version = "0.4.2"

[[package]]
name = "stackr-mcp-server"
version = "0.4.2"

[[package]]
name = "stackr-services"
version = "0.4.2"

[[package]]
name = "stacksafe"
version = "0.1.4"
`;
  const out = rewriteLockVersions(lock, '0.5.0');
  for (const n of [
    'stackr-cli',
    'stackr-core',
    'stackr-gui',
    'stackr-mcp',
    'stackr-mcp-server',
    'stackr-services',
  ]) {
    assert.match(out, new RegExp(`name = "${n}"\\nversion = "0\\.5\\.0"`));
  }
  assert.match(out, /name = "stacksafe"\nversion = "0\.1\.4"/);
});
