import { act, render, screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { initialEditorState, useEditor } from '../editor/editorStore'
import { UsedBy } from './UsedBy'
import { resetUsages, useUsages } from './usagesStore'

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn(async () => ({ state: 'ready' })) }))

const ref = (
	relPath: string,
	line: number,
	caller: string | null,
	confidence = 'viaImport',
	candidates: string[] = [],
) => ({ relPath, line, caller, confidence, candidates })
const usage = (usedBy: ReturnType<typeof ref>[], importedBy: [string, number][] = []) => ({
	name: 'charge',
	kind: 'function',
	line: 1,
	usedBy,
	importedBy,
})
const openFileAt = vi.fn(async () => {})
const show = (state: object) => act(() => useUsages.setState(state as never))

beforeEach(() => {
	vi.clearAllMocks()
	resetUsages()
	useEditor.setState({ ...initialEditorState, openFileAt })
})

describe('UsedBy', () => {
	it('shows callers grouped by file with a confidence badge', () => {
		render(<UsedBy />)
		show({
			status: 'ready',
			usages: [usage([ref('a.ts', 3, 'checkout'), ref('a.ts', 9, 'refund'), ref('b.ts', 2, null, 'sameFile')])],
		})
		expect(screen.getByRole('heading', { name: /^charge/ })).toBeInTheDocument()
		expect(screen.getByRole('heading', { name: 'a.ts' })).toBeInTheDocument()
		expect(screen.getByRole('heading', { name: 'b.ts' })).toBeInTheDocument()
		const first = screen.getAllByRole('button', { name: /checkout/ })[0]
		expect(first).toHaveTextContent('3')
		expect(within(first).getByText('via import')).toBeInTheDocument()
		expect(screen.getByText('same file')).toBeInTheDocument()
	})

	it("by-name results say 'matched by name only' and list candidates", () => {
		render(<UsedBy />)
		show({ status: 'ready', usages: [usage([ref('c.ts', 4, 'view', 'byName', ['a/util.ts', 'b/util.ts'])])] })
		expect(screen.getByText(/matched by name only/i)).toBeInTheDocument()
		expect(screen.getByText(/a\/util\.ts/)).toBeInTheDocument()
		expect(screen.getByText(/b\/util\.ts/)).toBeInTheDocument()
	})

	it('empty state says nothing in this project calls it', () => {
		render(<UsedBy />)
		show({ status: 'ready', usages: [usage([])] })
		expect(screen.getByText(/nothing in this project calls it/i)).toBeInTheDocument()
	})

	it('says when the selection declares no function, class or type', () => {
		render(<UsedBy />)
		show({ status: 'ready', usages: [] })
		expect(screen.getByText(/no function, class or type is declared in the selection/i)).toBeInTheDocument()
	})

	it('indexing state shows progress instead of an empty list', () => {
		render(<UsedBy />)
		show({ status: 'indexing', usages: [], progress: { done: 40, total: 200 } })
		expect(screen.getByText(/indexing/i)).toHaveTextContent('40 of 200')
		expect(screen.queryByText(/nothing in this project/i)).toBeNull()
	})

	it('index unavailable shows the reason', () => {
		render(<UsedBy />)
		show({ status: 'unavailable', usages: [], message: 'Index location is not writable' })
		expect(screen.getByRole('alert')).toHaveTextContent('Index location is not writable')
	})

	it('lists the files that import it', () => {
		render(<UsedBy />)
		show({
			status: 'ready',
			usages: [
				usage(
					[],
					[
						['a.ts', 1],
						['b.ts', 5],
					],
				),
			],
		})
		expect(screen.getByText(/imported by 2 files/i)).toBeInTheDocument()
	})

	it('clicking a caller opens the file at its line', async () => {
		render(<UsedBy />)
		show({ status: 'ready', usages: [usage([ref('a.ts', 3, 'checkout')])] })
		await userEvent.click(screen.getByRole('button', { name: /checkout/ }))
		expect(openFileAt).toHaveBeenCalledWith('a.ts', 3)
	})

	it('shows a loading state', () => {
		render(<UsedBy />)
		show({ status: 'loading', usages: [] })
		expect(screen.getByText(/looking up usages/i)).toBeInTheDocument()
	})
})
