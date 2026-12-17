import { describe, it } from 'node:test'
import assert from 'node:assert/strict'
import { parseSearchHits, validSearchQuery } from './packageSearch.ts'

describe('validSearchQuery', () => {
  it('accepts package-name queries', () => {
    for (const q of ['ripgrep', 'jq', '@scope/pkg', 'python3.12', 'g++', 'a-b_c']) {
      assert.equal(validSearchQuery(q), true, q)
    }
  })

  it('rejects flags, spaces, shell syntax, and empty input', () => {
    for (const q of ['', '-rf', '--json', 'a b', 'x;rm', '$(id)', 'a|b', 'x'.repeat(101), undefined, 3]) {
      assert.equal(validSearchQuery(q), false, String(q))
    }
  })
})

describe('parseSearchHits', () => {
  it('maps CLI kebab-case keys and drops malformed rows', () => {
    const hits = parseSearchHits([
      { 'name': 'ripgrep', 'provider': 'cargo', 'version': '16.0.0', 'manager-installed': true, 'kind': 'registry' },
      { 'name': 'ripgrep', 'provider': 'recipe', 'description': 'ripgrep', 'manager-installed': true, 'kind': 'recipe' },
      { provider: 'npm' },
      null,
    ])
    assert.equal(hits.length, 2)
    assert.deepEqual(hits[0], {
      name: 'ripgrep',
      provider: 'cargo',
      version: '16.0.0',
      description: undefined,
      managerInstalled: true,
      kind: 'registry',
    })
    assert.equal(hits[1].kind, 'recipe')
    assert.deepEqual(parseSearchHits({}), [])
  })
})
