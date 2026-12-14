import { invoke } from '@tauri-apps/api/core'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { resetUsages, useUsages } from './usagesStore'

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }))

const target = { path: 'lib/pay.ts', startLine: 1, endLine: 3 }
const usage = {
	name: 'charge',
	kind: 'function',
	line: 1,
	usedBy: [{ relPath: 'a.ts', line: 3, caller: 'checkout', confidence: 'viaImport', candidates: [] }],
	importedBy: [['a.ts', 1]],
}
const status = (state: string, extra = {}) => ({
	state,
	root: '/p',
	done: 0,
	total: 0,
	files: 0,
	symbols: 0,
	message: null,
	...extra,
})

function backend(opts: { status?: unknown; usages?: unknown; fail?: unknown }) {
	vi.mocked(invoke).mockImplementation((async (cmd: string) => {
		if (opts.fail) throw opts.fail
		return cmd === 'index_status' ? (opts.status ?? status('ready')) : (opts.usages ?? [usage])
	}) as never)
}

beforeEach(() => {
	vi.clearAllMocks()
	resetUsages()
})

describe('usages store', () => {
	it('loads usages for the target and becomes ready', async () => {
		backend({})
		await useUsages.getState().load(target)
		expect(vi.mocked(invoke)).toHaveBeenCalledWith('symbol_usages', {
			relPath: 'lib/pay.ts',
			startLine: 1,
			endLine: 3,
		})
		expect(useUsages.getState()).toMatchObject({ status: 'ready', usages: [usage] })
	})

	it('no target resets to idle', async () => {
		backend({})
		await useUsages.getState().load(target)
		await useUsages.getState().load(null)
		expect(useUsages.getState()).toMatchObject({ status: 'idle', usages: [] })
	})

	it('while indexing with nothing found yet it reports progress, not an empty list', async () => {
		backend({ status: status('indexing', { done: 40, total: 200 }), usages: [] })
		await useUsages.getState().load(target)
		expect(useUsages.getState()).toMatchObject({ status: 'indexing', progress: { done: 40, total: 200 } })
	})

	it('while indexing, partial results are still shown', async () => {
		backend({ status: status('indexing', { done: 1, total: 2 }) })
		await useUsages.getState().load(target)
		expect(useUsages.getState()).toMatchObject({ status: 'ready', usages: [usage] })
	})

	it('a disabled index is unavailable with its reason', async () => {
		backend({ status: status('disabled', { message: 'Index location is not writable' }) })
		await useUsages.getState().load(target)
		expect(useUsages.getState()).toMatchObject({ status: 'unavailable', message: 'Index location is not writable' })
	})

	it('a failing command is unavailable with the error text', async () => {
		backend({ fail: 'No folder is open' })
		await useUsages.getState().load(target)
		expect(useUsages.getState()).toMatchObject({ status: 'unavailable', message: 'No folder is open' })
	})

	it('a stale response from an older target is ignored', async () => {
		let resolveOld: (v: unknown) => void = () => {}
		vi.mocked(invoke).mockImplementationOnce((async () => status('ready')) as never) // status for old
		vi.mocked(invoke).mockImplementationOnce((() => new Promise((r) => (resolveOld = r))) as never) // old usages hang
		const old = useUsages.getState().load({ ...target, path: 'old.ts' })
		await Promise.resolve()
		backend({ usages: [{ ...usage, name: 'fresh' }] })
		await useUsages.getState().load({ ...target, path: 'new.ts' })
		resolveOld([{ ...usage, name: 'stale' }])
		await old
		expect(useUsages.getState().usages.map((u) => u.name)).toEqual(['fresh'])
	})
})
