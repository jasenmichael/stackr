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

  it('treats desired-state package commands as mutates', () => {
    for (const raw of [['apply'], ['install-package', 'jq'], ['packages', 'add', 'jq'], ['packages', 'remove', 'jq']]) {
      const live = normalizeRunArgs(raw, false)
      assert.equal(live.mutate, true, raw.join(' '))
      assert.ok(live.args.includes('--yes'), raw.join(' '))
      const plan = normalizeRunArgs(raw, true)
      assert.ok(plan.args.includes('--dry-run') && plan.args.includes('--json'), raw.join(' '))
    }
    assert.equal(normalizeRunArgs(['packages', 'list'], false).mutate, false)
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

  it('allows host/cache/init/override/adopt', () => {
    assert.equal(normalizeRunArgs(['host', 'scan'], false).mutate, true)
    assert.ok(normalizeRunArgs(['host', 'scan'], false).args.includes('--yes'))
    assert.equal(normalizeRunArgs(['cache', 'status'], false).mutate, false)
    assert.equal(normalizeRunArgs(['cache', 'prune'], false).mutate, true)
    assert.equal(normalizeRunArgs(['init'], false).mutate, true)
    const ov = normalizeRunArgs(['override', 'jq', '--mode', 'provider', '--provider', 'nix'], false)
    assert.equal(ov.mutate, true)
    assert.ok(ov.args.includes('--yes'))
    const ad = normalizeRunArgs(['adopt', 'jq', '--reinstall'], false)
    assert.equal(ad.mutate, true)
    assert.ok(ad.args.includes('--yes'))
  })

})

describe('scrubSecret', () => {
  it('redacts password from output', () => {
    assert.equal(scrubSecret('pw=secret123 end', 'secret123'), 'pw=[redacted] end')
  })
})
