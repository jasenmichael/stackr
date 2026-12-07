import assert from 'node:assert/strict'
import { describe, it } from 'node:test'
import { createLineBuffer, scrubSecret } from './stackr.ts'
import { normalizeRunArgs } from './runArgs.ts'

describe('createLineBuffer', () => {
  it('emits complete lines and flushes remainder', () => {
    const lines: string[] = []
    const buf = createLineBuffer(l => lines.push(l))
    buf.push('a\nb\n')
    buf.push('c')
    assert.deepEqual(lines, ['a', 'b'])
    buf.flush()
    assert.deepEqual(lines, ['a', 'b', 'c'])
  })

  it('handles CRLF and split chunks', () => {
    const lines: string[] = []
    const buf = createLineBuffer(l => lines.push(l))
    buf.push('hello\r')
    buf.push('\nwor')
    buf.push('ld\n')
    assert.deepEqual(lines, ['hello', 'world'])
  })
})

describe('normalizeRunArgs', () => {
  it('adds --yes for mutate', () => {
    const { args, mutate } = normalizeRunArgs(['install', 'jq'], false)
    assert.equal(mutate, true)
    assert.ok(args.includes('--yes'))
  })

  it('adds --dry-run --json for plan', () => {
    const { args, mutate } = normalizeRunArgs(['install', 'jq'], true)
    assert.equal(mutate, true)
    assert.ok(args.includes('--dry-run'))
    assert.ok(args.includes('--json'))
  })

  it('rejects unsafe args', () => {
    assert.throws(() => normalizeRunArgs(['install', 'jq;rm'], false), /unsafe/)
  })

  it('treats skills sync/add/remove/update as mutate with --yes', () => {
    for (const sub of ['sync', 'add', 'remove', 'update', 'install']) {
      const raw = sub === 'add' || sub === 'remove' || sub === 'update'
        ? ['skills', sub, 'jasenmichael/stackr']
        : ['skills', sub]
      const { args, mutate } = normalizeRunArgs(raw, false)
      assert.equal(mutate, true, sub)
      assert.ok(args.includes('--yes'), sub)
    }
  })

  it('skills dry-run skips --json', () => {
    const { args, mutate } = normalizeRunArgs(['skills', 'sync'], true)
    assert.equal(mutate, true)
    assert.ok(args.includes('--dry-run'))
    assert.ok(!args.includes('--json'))
  })
})

describe('scrubSecret', () => {
  it('redacts password from output', () => {
    assert.equal(scrubSecret('pw=secret123 end', 'secret123'), 'pw=[redacted] end')
  })
})
