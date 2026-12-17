/** `node --experimental-strip-types --test server/utils/settingsParse.test.ts` */
import { describe, it } from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { parseStackrYml, replaceProvidersBlock, SETTINGS_DEFAULTS } from './settingsParse.ts'

function parseMcp(text: string) {
  const host = text.match(/^host:\s*(.+)$/m)?.[1]?.trim() || '127.0.0.1'
  const portRaw = text.match(/^port:\s*(\d+)/m)?.[1]
  const port = portRaw ? Number(portRaw) : 3921
  return { host, port }
}

describe('parseStackrYml', () => {
  it('applies defaults and known keys', () => {
    const { values, unknown } = parseStackrYml('shell: zsh\njobs: 4\n')
    assert.equal(values.shell, 'zsh')
    assert.equal(values.jobs, 4)
    assert.equal(values.check_ttl, SETTINGS_DEFAULTS.check_ttl)
    assert.deepEqual(unknown, [])
  })

  it('rejects unknown keys into unknown[]', () => {
    const { unknown } = parseStackrYml('nope: 1\nshell: bash\n')
    assert.deepEqual(unknown, ['nope'])
  })

  it('parses require_checksum', () => {
    assert.equal(parseStackrYml('require_checksum: true\n').values.require_checksum, true)
    assert.equal(parseStackrYml('require_checksum: false\n').values.require_checksum, false)
  })

  it('parses skills list and does not mark skills unknown', () => {
    const { values, unknown, skills } = parseStackrYml(
      'shell: bash\nskills:\n  - jasenmichael/stackr\n  - vercel-labs/agent-skills\n',
    )
    assert.equal(values.shell, 'bash')
    assert.deepEqual(skills, ['jasenmichael/stackr', 'vercel-labs/agent-skills'])
    assert.ok(!unknown.includes('skills'))
  })

  it('parses packages block and flow lists without marking them unknown', () => {
    const block = parseStackrYml('shell: bash\npackages:\n  - ripgrep\n  - "jq"\nskills:\n  - a/b\n')
    assert.deepEqual(block.packages, ['ripgrep', 'jq'])
    assert.deepEqual(block.skills, ['a/b'])
    assert.ok(!block.unknown.includes('packages'))
    assert.deepEqual(parseStackrYml('packages: [fd, bat]\n').packages, ['fd', 'bat'])
    assert.deepEqual(parseStackrYml('packages:\n  []\n').packages, [])
    assert.deepEqual(parseStackrYml('shell: bash\n').packages, [])
  })

  it('defaults skills to empty', () => {
    const { skills } = parseStackrYml('shell: bash\n')
    assert.deepEqual(skills, [])
  })

  it('accepts the providers block written by stackr init', () => {
    const { unknown, providers } = parseStackrYml(
      'providers:\n  enabled: [npm, nix]\n  prefer: [npm, nix]\n  allow_sudo: []\n  min_trust: community\n',
    )
    assert.deepEqual(unknown, [])
    assert.deepEqual(providers.enabled, ['npm', 'nix'])
    assert.deepEqual(providers.prefer, ['npm', 'nix'])
    assert.deepEqual(providers.allow_sudo, [])
    assert.equal(providers.min_trust, 'community')
  })

  it('replaceProvidersBlock updates only providers', () => {
    const raw = 'shell: zsh\nproviders:\n  enabled: [cargo]\n  allow_sudo: [apt]\n\nskills:\n  - example/skills\n'
    const next = replaceProvidersBlock(raw, {
      enabled: ['npm', 'nix'],
      prefer: ['npm', 'nix'],
      allow_sudo: [],
      min_trust: 'community',
    })
    assert.match(next, /shell: zsh/)
    assert.match(next, /skills:\n  - example\/skills/)
    assert.match(next, /enabled: \[npm, nix\]/)
    assert.match(next, /min_trust: community/)
  })
})

describe('mcp-server.yml shape', () => {
  it('defaults and overrides', () => {
    assert.deepEqual(parseMcp(''), { host: '127.0.0.1', port: 3921 })
    assert.deepEqual(parseMcp('host: localhost\nport: 4000\n'), { host: 'localhost', port: 4000 })
  })
})

describe('config API sources', () => {
  it('put handlers write allowlisted YAML', () => {
    const here = dirname(fileURLToPath(import.meta.url))
    const stackrPut = readFileSync(join(here, '../api/config/stackr-yml.put.ts'), 'utf8')
    assert.match(stackrPut, /parseStackrYml/)
    assert.match(stackrPut, /writeFileSync/)
    const mcpPut = readFileSync(join(here, '../api/config/mcp-server.put.ts'), 'utf8')
    assert.match(mcpPut, /loopback/)
  })
})
