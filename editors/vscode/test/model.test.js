// FEAT-VSCODE-001
// REQ-CORE-022

const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs/promises');
const os = require('node:os');
const path = require('node:path');

const {
  collectInlineNavigationTargets,
  loadSpecModel,
  lookupTrace,
  normalizeRelativePath,
  openTargetsForSpecId,
  resolveWorkspaceContext,
  resolveIssueTarget
} = require('../src/model');

const proof = {
  criterion: 'REQ-AUTH-001#criterion.invalid-credentials',
  id: 'default'
};
const graph = {
  schema_version: 'mitase/cli/v2',
  operation: 'report graph',
  status: 'complete',
  diagnostics: [],
  data: { contract_version: 'mitase/graph-report/v2', active_profile: 'default', profiles: [], items: [
    {
      id: 'PHIL-AUTH-001', kind: 'philosophy', title: 'Generic failures',
      source: 'spec/specification.yaml', criteria: [], bindings: [],
      authored_relations: [], derived_relations: []
    },
    {
      id: 'POL-AUTH-001', kind: 'policy', title: 'Generic login response',
      source: 'spec/specification.yaml', criteria: [], bindings: [],
      authored_relations: [{ relation: 'governed-by', source: 'POL-AUTH-001#rule.generic-failure', targets: ['PHIL-AUTH-001#principle.generic-failure'] }],
      derived_relations: []
    },
    {
      id: 'REQ-AUTH-001', kind: 'requirement', title: 'Invalid credentials',
      source: 'spec/specification.yaml',
      criteria: [{
        id: 'REQ-AUTH-001#criterion.invalid-credentials',
        implementation_targets: ['FEAT-AUTH-001#binding.implementation/target.submit', 'FEAT-AUTH-001#binding.implementation/target.handler'],
        verification_targets: ['REQ-AUTH-001#binding.proof-default/target.owner-1']
      }],
      authored_relations: [{ relation: 'governed-by', source: 'REQ-AUTH-001#criterion.invalid-credentials', targets: ['POL-AUTH-001#rule.generic-failure'] }],
      derived_relations: [],
      bindings: [{ role: 'verification', targets: [{
        adapter: 'rust', path: 'tests/login.rs', selector: { kind: 'test', name: 'invalid_credentials' }, claims: [{ kind: 'verifies', proof }]
      }] }]
    },
    {
      id: 'FEAT-AUTH-001', kind: 'feature', title: 'Login',
      source: 'spec/specification.yaml', criteria: [],
      authored_relations: [], derived_relations: [],
      bindings: [{ role: 'implementation', targets: [
        { adapter: 'typescript', path: 'web/login.ts', selector: { kind: 'symbol', name: 'submitLogin' }, claims: [{ kind: 'satisfies', criterion: proof.criterion }] },
        { adapter: 'rust', path: 'api/login.rs', selector: { kind: 'symbol', name: 'login' }, claims: [{ kind: 'satisfies', criterion: proof.criterion }] }
      ] }]
    }
  ] }
};

async function createWorkspace() {
  const workspaceRoot = await fs.mkdtemp(path.join(os.tmpdir(), 'mitase-vscode-v3-'));
  await fs.mkdir(path.join(workspaceRoot, 'spec'), { recursive: true });
  await fs.mkdir(path.join(workspaceRoot, 'bin'), { recursive: true });
  await fs.mkdir(path.join(workspaceRoot, 'api'), { recursive: true });
  await fs.mkdir(path.join(workspaceRoot, 'web'), { recursive: true });
  await fs.mkdir(path.join(workspaceRoot, 'tests'), { recursive: true });
  await fs.writeFile(path.join(workspaceRoot, 'mitase.yaml'), 'schema: mitase/config/v2\n');
  await fs.writeFile(
    path.join(workspaceRoot, 'spec/specification.yaml'),
    'requirements:\n  REQ-AUTH-001:\n    statement: Invalid credentials return a generic error.\n'
  );
  const binaryPath = path.join(workspaceRoot, 'bin/mitase');
  const encodedGraph = JSON.stringify(JSON.stringify(graph));
  await fs.writeFile(binaryPath, `#!/usr/bin/env node\nprocess.stdout.write(${encodedGraph} + '\\n')\n`);
  await fs.chmod(binaryPath, 0o755);
  return { workspaceRoot, specRoot: path.join(workspaceRoot, 'spec'), binaryPath };
}

test('loadSpecModel consumes the official semantic graph projection', async () => {
  const workspace = await createWorkspace();
  const model = await loadSpecModel(workspace.workspaceRoot, workspace.binaryPath);

  assert.deepEqual([...model.byKind.keys()], ['philosophy', 'policy', 'requirement', 'feature']);
  assert.equal(model.byId.get('REQ-AUTH-001').documentPath, 'spec/specification.yaml');
  assert.deepEqual(model.byId.get('REQ-AUTH-001').linkedPolicies, ['POL-AUTH-001']);
  assert.deepEqual(model.byId.get('REQ-AUTH-001').linkedFeatures, ['FEAT-AUTH-001']);
  assert.deepEqual(model.byId.get('FEAT-AUTH-001').linkedRequirements, ['REQ-AUTH-001']);
});

test('lookupTrace links implementation files back to governed requirements', async () => {
  const workspace = await createWorkspace();
  const model = await loadSpecModel(workspace.workspaceRoot, workspace.binaryPath);
  const trace = lookupTrace(model, path.join(workspace.workspaceRoot, 'api/login.rs'));

  assert.equal(trace.status, 'owned');
  assert.deepEqual(trace.matchedOwners.map((item) => item.id), ['FEAT-AUTH-001']);
  assert.deepEqual(trace.requirements.map((item) => item.id), ['REQ-AUTH-001']);
  assert.deepEqual(trace.policies.map((item) => item.id), ['POL-AUTH-001']);
  assert.deepEqual(trace.philosophies.map((item) => item.id), ['PHIL-AUTH-001']);
});

test('lookupTrace links exact native tests to their proof owner', async () => {
  const workspace = await createWorkspace();
  const model = await loadSpecModel(workspace.workspaceRoot, workspace.binaryPath);
  const trace = lookupTrace(model, path.join(workspace.workspaceRoot, 'tests/login.rs'));

  assert.equal(trace.status, 'owned');
  assert.deepEqual(trace.matchedOwners.map((item) => item.id), ['REQ-AUTH-001']);
  assert.deepEqual(trace.features.map((item) => item.id), ['FEAT-AUTH-001']);
});

test('openTargetsForSpecId returns the source and projected exact feature targets', async () => {
  const workspace = await createWorkspace();
  const model = await loadSpecModel(workspace.workspaceRoot, workspace.binaryPath);
  const targets = openTargetsForSpecId(model, 'FEAT-AUTH-001');

  assert.equal(targets[0].kind, 'document');
  assert.ok(targets.some((target) => target.path.endsWith(path.join('api', 'login.rs'))));
  assert.ok(targets.some((target) => target.path.endsWith(path.join('web', 'login.ts'))));
});

test('resolveIssueTarget selects the ID-keyed v3 source entry', async () => {
  const workspace = await createWorkspace();
  const model = await loadSpecModel(workspace.workspaceRoot, workspace.binaryPath);
  const target = await resolveIssueTarget(
    { subject: 'requirement REQ-AUTH-001', location: 'status', message: 'status is broken' },
    model,
    workspace.workspaceRoot
  );

  assert.ok(target.path.endsWith(path.join('spec', 'specification.yaml')));
  assert.equal(target.range.line, 1);
});

test('normalizeRelativePath keeps repository relative paths portable', () => {
  assert.equal(normalizeRelativePath('.\\src\\feature.js'), 'src/feature.js');
});

test('resolveWorkspaceContext finds the repository root from a configured custom root', async () => {
  const workspace = await createWorkspace();
  const context = await resolveWorkspaceContext(workspace.specRoot);

  assert.equal(context.workspaceRoot, workspace.workspaceRoot);
  assert.equal(context.specRoot, null);
});

test('collectInlineNavigationTargets finds v3 IDs and exact references', () => {
  const targets = collectInlineNavigationTargets(`
requirements:
  REQ-AUTH-001:
    governed_by: [POL-AUTH-001#rule.generic-failure]
    verifies: tests/login.rs#test=invalid_credentials
features:
  FEAT-AUTH-001:
    targets:
      submit: web/login.ts#symbol=submitLogin
`);

  assert.deepEqual(
    targets
      .filter((target) => target.kind === 'specId')
      .map((target) => target.id),
    ['REQ-AUTH-001', 'POL-AUTH-001', 'FEAT-AUTH-001']
  );
  assert.deepEqual(
    targets.filter((target) => target.kind === 'traceFile').map((target) => target.file),
    ['tests/login.rs', 'web/login.ts']
  );
  assert.deepEqual(
    targets
      .filter((target) => target.kind === 'traceSymbol')
      .map((target) => [target.file, target.symbol]),
    [['tests/login.rs', 'invalid_credentials'], ['web/login.ts', 'submitLogin']]
  );
});
