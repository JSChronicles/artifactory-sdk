import {test} from 'node:test';
import assert from 'node:assert/strict';
import {verifyPR, verifyFiles, checksReady} from './release-guard.mjs';

const repo = {full_name: 'owner/sdk'};
const pr = {
  state: 'open', draft: false, user: {login: 'python-release-bot[bot]'},
  base: {repo, ref: 'main', sha: 'base'},
  head: {repo, ref: 'release-please--branches--main--components--sdk', sha: 'head'},
  labels: [{name: 'autorelease: pending'}], changed_files: 4, commits: 1,
};
const files = ['.release-please-manifest.json', 'CHANGELOG.md', 'Cargo.toml', 'Cargo.lock']
  .map((filename, i) => ({
    filename, status: 'modified', additions: 1, deletions: i === 1 ? 0 : 1,
    patch: ['+{".":"0.2.0"}', '+## [0.2.0]'][i] ??
      ' name = "sdk"\n-version = "0.1.1"\n+version = "0.2.0"\n context',
  }));
const runs = ['rust.yaml', 'release.yml'].map((file, i) => ({
  path: '.github/workflows/' + file, event: 'pull_request', actor: pr.user, head_sha: 'head',
  status: 'completed', conclusion: 'success',
  jobs: [{name: i ? 'validate' : 'check', conclusion: 'success', steps: [
    'Check the proposed version against the previous release', 'Validate the release before tagging',
  ].map(name => ({name, conclusion: 'success'}))}],
}));

test('accept only the current release bot PR on main', () => {
  const check = input => verifyPR(input, repo.full_name, 'base', 'head');
  check(pr);
  for (const change of [
    {user: {login: 'other'}}, {commits: 2}, {changed_files: 5}, {draft: true}, {labels: []},
    {base: {...pr.base, sha: 'new'}}, {head: {...pr.head, sha: 'new'}},
    {head: {...pr.head, repo: {full_name: 'fork/sdk'}}}, {head: {...pr.head, ref: 'feat/test'}},
  ]) assert.throws(() => check({...pr, ...change}));
});

test('reject unrelated edits, dependency changes and invalid version bumps', () => {
  const check = input => verifyFiles(input, 'sdk', '0.1.1');
  check(files);
  for (const [index, change] of [
    [0, {patch: '+{".":"0.1.0"}'}], [1, {deletions: 1}], [2, {filename: 'src/lib.rs'}],
    [2, {additions: 2}], [3, {patch: files[3].patch.replace('sdk', 'dependency')}],
  ]) {
    const copy = structuredClone(files);
    Object.assign(copy[index], change);
    assert.throws(() => check(copy));
  }
});

test('wait for both workflows and reject failed, skipped or stale checks', () => {
  assert(checksReady(runs, 'head'));
  assert(!checksReady(runs.slice(0, 1), 'head'));
  assert.throws(() => checksReady(runs, 'other'));
  const human = structuredClone(runs);
  human[0].actor.login = 'someone-else';
  assert.throws(() => checksReady(human, 'head'));
  for (const status of ['failure', 'skipped']) {
    const copy = structuredClone(runs);
    copy[1].jobs[0].steps[0].conclusion = status;
    assert.throws(() => checksReady(copy, 'head'));
    copy[0].conclusion = status;
    assert.throws(() => checksReady(copy, 'head'));
  }
});
