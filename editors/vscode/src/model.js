// FEAT-VSCODE-001

const fs = require('node:fs/promises');
const path = require('node:path');
const { execFile } = require('node:child_process');


const MAX_BUFFER_BYTES = 10 * 1024 * 1024
const SOURCE_LOCATION_LANGUAGES = new Set([
  'rust',
  'python',
  'typescript',
  'javascript',
  'shell',
  'yaml',
  'json',
  'markdown',
  'gitignore'
])
const SPEC_KINDS = ['philosophy', 'policy', 'requirement', 'feature']

function toPosixPath(value) {
  return String(value).replace(/\\/g, '/')
}

function toSystemPath(value) {
  return String(value).split('/').join(path.sep)
}

function normalizeRelativePath(value) {
  if (!value) {
    return ''
  }

  const normalized = path.posix.normalize(toPosixPath(value))
  if (normalized === '.') {
    return ''
  }

  return normalized.replace(/^\.\//, '')
}

async function pathExists(filePath) {
  try {
    await fs.access(filePath)
    return true
  } catch {
    return false
  }
}

async function resolveWorkspaceContext(startPath) {
  const resolved = path.resolve(startPath)
  let current = resolved
  while (true) {
    if (await pathExists(path.join(current, 'mitase.yaml'))) {
      return { workspaceRoot: current, specRoot: null }
    }
    const parent = path.dirname(current)
    if (parent === current) {
      return null
    }
    current = parent
  }
}

function anchorItemId(value) {
  if (typeof value !== 'string') {
    return null
  }
  const [itemId] = value.split('#')
  return /^[A-Z][A-Z0-9-]*$/u.test(itemId || '') ? itemId : null
}

function selectorSymbols(selector) {
  if (!selector || typeof selector !== 'object' || Array.isArray(selector)) {
    return []
  }
  if (
    ['symbol', 'test'].includes(selector.kind) &&
    typeof selector.name === 'string' &&
    selector.name.trim()
  ) {
    return [selector.name.trim()]
  }
  return []
}

function targetTraceReference(target) {
  if (!target || typeof target !== 'object' || Array.isArray(target)) {
    return null
  }
  if (typeof target.path !== 'string' || !target.path.trim()) {
    return null
  }
  return {
    file: normalizeRelativePath(target.path),
    symbols: selectorSymbols(target.selector),
    docContains: []
  }
}

function appendGroupedReference(groups, language, reference) {
  if (!reference) {
    return
  }
  const key = typeof language === 'string' && language.trim() ? language.trim() : 'unknown'
  if (!groups[key]) {
    groups[key] = []
  }
  groups[key].push(reference)
}

function relationItemIds(item, relationName) {
  return [...new Set(
    [...(item.authored_relations || []), ...(item.derived_relations || [])]
      .filter((relation) => relation.relation === relationName)
      .flatMap((relation) => relation.targets || [])
      .map(anchorItemId)
      .filter(Boolean)
  )].sort()
}

function createGraphEntry(item, workspaceRoot) {
  const entry = {
    kind: item.kind,
    id: item.id,
    title: item.title,
    documentPath: normalizeRelativePath(path.relative(workspaceRoot, path.join(workspaceRoot, toSystemPath(item.source)))),
    linkedPhilosophies: [],
    linkedPolicies: [],
    linkedRequirements: [],
    linkedFeatures: [],
    verificationTargets: {},
    implementationTargets: {}
  }

  if (item.kind === 'policy') {
    entry.linkedPhilosophies = relationItemIds(item, 'governed-by')
  }
  if (item.kind === 'requirement') {
    entry.linkedPolicies = relationItemIds(item, 'governed-by')
    for (const criterion of item.criteria || []) {
      for (const reference of criterion.implementation_targets || []) {
        const featureId = anchorItemId(reference)
        if (featureId) {
          entry.linkedFeatures.push(featureId)
        }
      }
    }
    entry.linkedFeatures = [...new Set(entry.linkedFeatures)].sort()
  }

  for (const binding of item.bindings || []) {
    const groups = binding.role === 'verification'
      ? entry.verificationTargets
      : binding.role === 'implementation'
        ? entry.implementationTargets
        : null
    for (const target of binding.targets || []) {
      if (groups) {
        appendGroupedReference(groups, target.adapter, targetTraceReference(target))
      }
      if (item.kind === 'feature') {
        for (const claim of target.claims || []) {
          if (claim.kind === 'satisfies') {
            const requirementId = anchorItemId(claim.criterion)
            if (requirementId) {
              entry.linkedRequirements.push(requirementId)
            }
          }
        }
      }
    }
  }

  entry.linkedRequirements = [...new Set(entry.linkedRequirements)].sort()
  return entry
}

function finalizeGraphRelationships(byId) {
  const requirements = [...byId.values()].filter((entry) => entry.kind === 'requirement')
  for (const requirement of requirements) {
    for (const featureId of requirement.linkedFeatures) {
      const feature = byId.get(featureId)
      if (feature && feature.kind === 'feature') {
        feature.linkedRequirements.push(requirement.id)
        feature.linkedRequirements = [...new Set(feature.linkedRequirements)].sort()
      }
    }
  }
}

async function loadSpecModel(workspaceRoot, binaryPath = 'mitase') {
  const context = await resolveWorkspaceContext(workspaceRoot)
  if (!context) {
    throw new Error('The selected folder is not inside a mitase workspace.')
  }
  const resolvedWorkspaceRoot = context.workspaceRoot
  const envelope = await runMitaseJson({
    workspaceRoot: resolvedWorkspaceRoot,
    binaryPath,
    args: ['report', 'graph', '.']
  })
  if (envelope?.schema_version !== 'mitase/cli/v2' || envelope.operation !== 'report graph' || !['complete', 'partial', 'unavailable'].includes(envelope.status)) {
    throw new Error('The mitase CLI returned an unsupported semantic graph envelope.')
  }
  const graph = envelope.data
  if (
    !graph ||
    graph.contract_version !== 'mitase/graph-report/v1' ||
    !Array.isArray(graph.items) ||
    !Array.isArray(graph.profiles)
  ) {
    throw new Error('The mitase CLI returned an unsupported semantic graph projection.')
  }

  const byId = new Map()
  const byKind = new Map(SPEC_KINDS.map((kind) => [kind, []]))
  for (const item of graph.items) {
    if (!item || typeof item.id !== 'string' || !byKind.has(item.kind)) {
      continue
    }
    const entry = createGraphEntry(item, resolvedWorkspaceRoot)
    byId.set(entry.id, entry)
    byKind.get(entry.kind).push(entry)
  }
  finalizeGraphRelationships(byId)
  for (const entries of byKind.values()) {
    entries.sort((left, right) => left.id.localeCompare(right.id))
  }

  return {
    workspaceRoot: resolvedWorkspaceRoot,
    specRoot: null,
    byId,
    byKind
  }
}

function summarizeEntry(entry) {
  return {
    id: entry.id,
    kind: entry.kind,
    title: entry.title,
    documentPath: entry.documentPath
  }
}

function sortedMapValues(map) {
  return [...map.values()].sort((left, right) => left.id.localeCompare(right.id))
}

function createOwnerMatch(owner, traceRole, language, reference, matchMode, symbol) {
  return {
    kind: owner.kind,
    id: owner.id,
    title: owner.title,
    documentPath: owner.documentPath,
    traceRole,
    language,
    file: reference.file,
    declaredSymbols: [...reference.symbols],
    matchedSymbol:
      matchMode === 'symbol' ? symbol : matchMode === 'wildcard' ? '*' : null,
    matchMode
  }
}

function matchTraceReference(reference, symbol) {
  if (!symbol) {
    return 'file'
  }

  if (reference.symbols.includes('*')) {
    return 'wildcard'
  }

  if (reference.symbols.includes(symbol)) {
    return 'symbol'
  }

  return null
}

function dedupeOwnerMatches(matches) {
  const seen = new Set()

  return matches.filter((match) => {
    const key = JSON.stringify([
      match.kind,
      match.id,
      match.traceRole,
      match.language,
      match.file,
      match.matchMode,
      match.matchedSymbol
    ])
    if (seen.has(key)) {
      return false
    }
    seen.add(key)
    return true
  })
}

function collectRelatedItems(model, owners) {
  const requirements = new Map()
  const features = new Map()
  const policies = new Map()
  const philosophies = new Map()

  for (const owner of owners) {
    if (owner.kind === 'requirement') {
      const requirement = model.byId.get(owner.id)
      if (!requirement) {
        continue
      }

      requirements.set(requirement.id, summarizeEntry(requirement))
      for (const featureId of requirement.linkedFeatures) {
        const feature = model.byId.get(featureId)
        if (feature) {
          features.set(feature.id, summarizeEntry(feature))
        }
      }
      collectRequirementContext(model, requirement, policies, philosophies)
      continue
    }

    if (owner.kind === 'feature') {
      const feature = model.byId.get(owner.id)
      if (!feature) {
        continue
      }

      features.set(feature.id, summarizeEntry(feature))
      for (const requirementId of feature.linkedRequirements) {
        const requirement = model.byId.get(requirementId)
        if (!requirement) {
          continue
        }

        requirements.set(requirement.id, summarizeEntry(requirement))
        collectRequirementContext(model, requirement, policies, philosophies)
      }
    }
  }

  return {
    requirements: sortedMapValues(requirements),
    features: sortedMapValues(features),
    policies: sortedMapValues(policies),
    philosophies: sortedMapValues(philosophies)
  }
}

function collectRequirementContext(model, requirement, policies, philosophies) {
  for (const policyId of requirement.linkedPolicies) {
    const policy = model.byId.get(policyId)
    if (!policy) {
      continue
    }

    policies.set(policy.id, summarizeEntry(policy))
    for (const philosophyId of policy.linkedPhilosophies) {
      const philosophy = model.byId.get(philosophyId)
      if (philosophy) {
        philosophies.set(philosophy.id, summarizeEntry(philosophy))
      }
    }
  }
}

function relativePathFromWorkspace(workspaceRoot, filePath) {
  const absolutePath = path.isAbsolute(filePath)
    ? filePath
    : path.join(workspaceRoot, filePath)
  return normalizeRelativePath(path.relative(workspaceRoot, absolutePath))
}

function lookupTrace(model, filePath, symbol) {
  const relativeFile = relativePathFromWorkspace(model.workspaceRoot, filePath)
  const matchedOwners = []
  const fileOnlyOwners = []

  for (const requirement of model.byKind.get('requirement')) {
    collectTraceMatches(requirement, 'test', requirement.verificationTargets)
  }

  for (const feature of model.byKind.get('feature')) {
    collectTraceMatches(feature, 'implementation', feature.implementationTargets)
  }

  function collectTraceMatches(owner, traceRole, groups) {
    for (const [language, references] of Object.entries(groups)) {
      for (const reference of references) {
        if (reference.file !== relativeFile) {
          continue
        }

        const matchMode = matchTraceReference(reference, symbol)
        if (matchMode) {
          matchedOwners.push(
            createOwnerMatch(owner, traceRole, language, reference, matchMode, symbol || null)
          )
        } else if (symbol) {
          fileOnlyOwners.push(
            createOwnerMatch(owner, traceRole, language, reference, 'file', null)
          )
        }
      }
    }
  }

  const dedupedMatches = dedupeOwnerMatches(matchedOwners)
  const dedupedFileOnly = dedupeOwnerMatches(fileOnlyOwners)
  const contextOwners = dedupedMatches.length > 0 ? dedupedMatches : dedupedFileOnly
  const related = collectRelatedItems(model, contextOwners)

  return {
    file: relativeFile,
    symbol: symbol || null,
    status:
      dedupedMatches.length > 0
        ? 'owned'
        : dedupedFileOnly.length > 0
          ? 'partial'
          : 'unowned',
    matchedOwners: dedupedMatches,
    fileOnlyOwners: dedupedFileOnly,
    ...related
  }
}

function specIdFromText(value) {
  const match = /\b(?:PHIL|POL|REQ|FEAT)-[A-Z0-9-]+\b/.exec(String(value || ''))
  return match ? match[0] : null
}

function collectInlineNavigationTargets(documentText) {
  const lines = String(documentText || '').split(/\r?\n/u)
  const targets = []
  const exactReference = /([A-Za-z0-9_./-]+\.(?:rs|tsx?|jsx?|py|go|java|cs|rb|sh))#(symbol|test)=([^\s"',\]}]+)/gu

  for (let line = 0; line < lines.length; line += 1) {
    const text = lines[line]
    for (const match of text.matchAll(/\b(?:PHIL|POL|REQ|FEAT)-[A-Z0-9-]+\b/gu)) {
      targets.push({
        kind: 'specId',
        id: match[0],
        line,
        startCharacter: match.index,
        endCharacter: match.index + match[0].length
      })
    }

    for (const match of text.matchAll(exactReference)) {
      const referenceStart = match.index
      const file = normalizeRelativePath(match[1])
      let symbol = match[3]
      try {
        symbol = decodeURIComponent(symbol)
      } catch {
        // Leave malformed escapes visible as authored text.
      }
      targets.push({
        kind: 'traceFile',
        file,
        line,
        startCharacter: referenceStart,
        endCharacter: referenceStart + match[1].length
      })
      const selectorStart = referenceStart + match[0].lastIndexOf(match[3])
      targets.push({
        kind: 'traceSymbol',
        file,
        symbol,
        line,
        startCharacter: selectorStart,
        endCharacter: selectorStart + match[3].length
      })
    }
  }

  return targets
}

function itemFromIssueSubject(issue, model) {
  const id = specIdFromText(issue.subject)
  return id ? model?.byId.get(id) || null : null
}

function parseTraceLocation(location) {
  if (typeof location !== 'string') {
    return null
  }

  const separator = location.indexOf(':')
  if (separator <= 0) {
    return null
  }

  const prefix = location.slice(0, separator)
  if (!SOURCE_LOCATION_LANGUAGES.has(prefix)) {
    return null
  }

  const rawPath = location.slice(separator + 1).trim()
  if (!rawPath) {
    return null
  }

  const systemPath = toSystemPath(rawPath)
  if (path.isAbsolute(systemPath)) {
    return path.normalize(systemPath)
  }

  const relativePath = normalizeRelativePath(rawPath)
  return relativePath || null
}

function looksLikeWorkspaceRelativeFile(value) {
  if (typeof value !== 'string' || !value.trim()) {
    return false
  }

  return (
    value === 'mitase.yaml' ||
    value.includes('/') ||
    value.includes('\\') ||
    /\.(?:ya?ml|rs|py|tsx?|jsx?|sh|bash|zsh|json|md)$/i.test(value)
  )
}

function formatDiagnosticMessage(issue) {
  const message = issue?.message || 'mitase reported an issue'
  return issue?.suggestion ? `${message}\nSuggestion: ${issue.suggestion}` : message
}

async function resolveIssueTarget(issue, model, workspaceRoot) {
  const traceLocation = parseTraceLocation(issue.location)
  const subjectItem = itemFromIssueSubject(issue, model)
  const locationPath =
    traceLocation ||
    (looksLikeWorkspaceRelativeFile(issue.location)
      ? issue.location
      : null) ||
    subjectItem?.documentPath ||
    'mitase.yaml'
  const normalizedLocation = toSystemPath(locationPath)
  const targetPath = path.isAbsolute(normalizedLocation)
    ? path.normalize(normalizedLocation)
    : path.join(workspaceRoot, normalizeRelativePath(normalizedLocation))
  const range = await resolveIssueRange(targetPath, issue, subjectItem)

  return { path: targetPath, range }
}

async function resolveIssueRange(targetPath, issue, subjectItem) {
  try {
    const contents = await fs.readFile(targetPath, 'utf8')
    return findIssueRange(contents, issue, subjectItem)
  } catch {
    return { line: 0, startCharacter: 0, endCharacter: 0 }
  }
}

function findIssueRange(contents, issue, subjectItem) {
  const lines = contents.split(/\r?\n/u)

  if (subjectItem) {
    const subjectRange = findSpecKeyRange(lines, subjectItem.id)
    if (subjectRange) {
      return subjectRange
    }
  }

  const searchTerms = []
  if (
    typeof issue.location === 'string' &&
    issue.location &&
    !parseTraceLocation(issue.location) &&
    !looksLikeWorkspaceRelativeFile(issue.location)
  ) {
    searchTerms.push(issue.location)
  }

  for (const term of searchTerms) {
    const range = findTermRange(lines, term)
    if (range) {
      return range
    }
  }

  return { line: 0, startCharacter: 0, endCharacter: 0 }
}

function findSpecKeyRange(lines, id) {
  const prefix = new RegExp(`^\\s*${id}:`, 'u')
  for (let line = 0; line < lines.length; line += 1) {
    const match = prefix.exec(lines[line])
    if (!match) {
      continue
    }
    const startCharacter = lines[line].indexOf(id, match.index)
    return { line, startCharacter, endCharacter: startCharacter + id.length }
  }
  return null
}

function findTermRange(lines, term, startLine = 0, endLine = lines.length) {
  for (let line = startLine; line < endLine; line += 1) {
    const startCharacter = lines[line].indexOf(term)
    if (startCharacter === -1) {
      continue
    }

    return {
      line,
      startCharacter,
      endCharacter: startCharacter + term.length
    }
  }

  return null
}

function runMitaseJson({ workspaceRoot, binaryPath, args }) {
  return new Promise((resolve, reject) => {
    execFile(
      binaryPath,
      args,
      { cwd: workspaceRoot, maxBuffer: MAX_BUFFER_BYTES },
      (error, stdout, stderr) => {
        const trimmedStdout = stdout.trim()

        if (trimmedStdout) {
          try {
            resolve(JSON.parse(trimmedStdout))
            return
          } catch (parseError) {
            reject(
              new Error(
                [
                  `Failed to parse JSON from \`${binaryPath} ${args.join(' ')}\`.`,
                  parseError.message,
                  stderr.trim() || trimmedStdout
                ]
                  .filter(Boolean)
                  .join('\n')
              )
            )
            return
          }
        }

        if (error?.code === 'ENOENT') {
          reject(
            new Error(
              `Could not execute \`${binaryPath}\`. Set \`mitase.binaryPath\` to the installed mitase CLI.`
            )
          )
          return
        }

        reject(new Error(stderr.trim() || error?.message || 'mitase command failed'))
      }
    )
  })
}

async function loadDiagnostics({ workspaceRoot, binaryPath, model }) {
  const result = await runMitaseJson({
    workspaceRoot,
    binaryPath,
    args: ['validate', '.', '--format', 'json']
  })

  const diagnostics = []
  for (const issue of result.issues || []) {
    const target = await resolveIssueTarget(issue, model, workspaceRoot)
    diagnostics.push({
      path: target.path,
      range: target.range,
      severity: issue.severity,
      code: issue.code,
      message: formatDiagnosticMessage(issue)
    })
  }

  return diagnostics
}

function openTargetsForSpecId(model, id) {
  const item = model.byId.get(id)
  if (!item) {
    return []
  }

  const targets = [
    {
      kind: 'document',
      label: `${id} definition`,
      description: item.documentPath,
      path: path.join(model.workspaceRoot, toSystemPath(item.documentPath)),
      searchText: id
    }
  ]

  const referenceGroups =
    item.kind === 'requirement'
      ? item.verificationTargets
      : item.kind === 'feature'
        ? item.implementationTargets
        : {}

  for (const [language, references] of Object.entries(referenceGroups)) {
    for (const reference of references) {
      targets.push({
        kind: 'trace',
        label: `${language}: ${reference.file}`,
        description: `${item.kind} ${id}`,
        path: path.join(model.workspaceRoot, toSystemPath(reference.file)),
        searchText:
          reference.symbols.find((symbol) => symbol && symbol !== '*') || null
      })
    }
  }

  const seen = new Set()
  return targets.filter((target) => {
    const key = `${target.kind}:${target.path}:${target.searchText || ''}`
    if (seen.has(key)) {
      return false
    }
    seen.add(key)
    return true
  })
}

module.exports = {
  collectInlineNavigationTargets,
  formatDiagnosticMessage,
  loadDiagnostics,
  loadSpecModel,
  lookupTrace,
  normalizeRelativePath,
  openTargetsForSpecId,
  resolveWorkspaceContext,
  resolveIssueTarget,
  runMitaseJson,
  specIdFromText
}
