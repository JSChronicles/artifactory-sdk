// Runs from trusted main. Never check out the release branch in this job.
import assert from 'node:assert/strict';
import {execFileSync} from 'node:child_process';
import {appendFileSync, readFileSync} from 'node:fs';
import {setTimeout as delay} from 'node:timers/promises';
import {fileURLToPath} from 'node:url';

const bot = 'python-release-bot[bot]';
const manifest = '.release-please-manifest.json';

export function verifyPR(pr, repo, base, head) {
  assert.equal(pr.state, 'open');
  assert.equal(pr.draft, false);
  assert.equal(pr.user.login, bot);
  assert.equal(pr.base.ref, 'main');
  assert.equal(pr.base.repo.full_name, repo);
  assert.equal(pr.base.sha, base, 'main advanced');
  assert.equal(pr.head.repo.full_name, repo);
  assert.equal(pr.head.ref, 'release-please--branches--main--components--' + repo.split('/')[1]);
  assert.equal(pr.head.sha, head, 'release PR changed');
  assert.equal(pr.commits, 1);
  assert.equal(pr.changed_files, 4);
  assert(pr.labels.some(label => label.name === 'autorelease: pending'));
}

export function verifyFiles(files, name, oldVersion) {
  const changes = new Map(files.map(file => [file.filename, file]));
  assert.deepEqual([...changes.keys()].sort(), [manifest, 'CHANGELOG.md', 'Cargo.lock', 'Cargo.toml']);
  assert(files.every(file => file.status === 'modified' && file.patch));
  const added = changes.get(manifest).patch.split('\n').filter(line => line.startsWith('+'));
  assert.equal(added.length, 1);
  const versions = JSON.parse(added[0].slice(1));
  const next = versions['.'];
  assert.deepEqual(Object.keys(versions), ['.']);
  assert.match(next, /^\d+\.\d+\.\d+$/);
  const previous = oldVersion.split('.').map(Number);
  const parts = next.split('.').map(Number);
  const first = parts.findIndex((n, i) => n !== previous[i]);
  assert(first >= 0 && parts[first] > previous[first], 'version must increase');

  for (const path of ['Cargo.toml', 'Cargo.lock']) {
    const {patch, additions, deletions} = changes.get(path);
    assert.equal(additions, 1);
    assert.equal(deletions, 1);
    assert(patch.includes(' name = "' + name + '"\n-version = "' + oldVersion + '"\n+version = "' + next + '"\n'));
  }
  const notes = changes.get('CHANGELOG.md');
  assert.equal(notes.deletions, 0);
  assert(notes.patch.includes('+## [' + next + ']'));
}

export function checksReady(runs, head) {
  for (const [workflow, job] of [['rust.yaml', 'check'], ['release.yml', 'validate']]) {
    const run = runs.find(r => r.path === '.github/workflows/' + workflow);
    if (!run || run.status !== 'completed') return false;
    assert.equal(run.head_sha, head);
    assert.equal(run.event, 'pull_request');
    assert.equal(run.actor.login, bot, 'release checks must be triggered by the app');
    assert.equal(run.conclusion, 'success', workflow + ' failed');
    const check = run.jobs.find(j => j.name === job);
    assert.equal(check?.conclusion, 'success', job + ' did not pass');
    if (job === 'validate') {
      for (const name of ['Check the proposed version against the previous release',
                          'Validate the release before tagging']) {
        assert.equal(check.steps.find(s => s.name === name)?.conclusion, 'success', name);
      }
    }
  }
  return true;
}

async function guard() {
  const {GITHUB_REPOSITORY: repo, GITHUB_SHA: base, PR_NUMBER: number} = process.env;
  assert.match(number, /^\d+$/);
  const api = path => JSON.parse(execFileSync('gh', ['api', 'repos/' + repo + '/' + path],
    {encoding: 'utf8', maxBuffer: 4 * 1024 * 1024}));
  const path = 'pulls/' + number;
  const pr = api(path);
  const head = pr.head.sha;
  verifyPR(pr, repo, base, head);
  const commit = api('commits/' + head);
  assert.equal(commit.author?.login, bot);
  assert.deepEqual(commit.parents.map(p => p.sha), [base]);
  verifyFiles(api(path + '/files'), repo.split('/')[1], JSON.parse(readFileSync(manifest, 'utf8'))['.']);

  for (let attempt = 0; attempt < 90; attempt++) {
    const runs = api('actions/runs?event=pull_request&head_sha=' + head).workflow_runs;
    for (const run of runs.filter(r => r.status === 'completed' && ['Rust', 'Release'].includes(r.name))) {
      run.jobs = api('actions/runs/' + run.id + '/jobs').jobs;
    }
    if (checksReady(runs, head)) {
      verifyPR(api(path), repo, base, head);
      appendFileSync(process.env.GITHUB_OUTPUT, 'head=' + head + '\n');
      return;
    }
    await delay(20000);
  }
  throw new Error('Timed out waiting for release checks');
}

if (process.argv[1] === fileURLToPath(import.meta.url)) await guard();
