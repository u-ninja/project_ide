import { beforeEach, describe, expect, it, vi } from 'vitest'
import { initialEditorState, useEditor, type Tab } from '../editor/editorStore'
import { initialSelectionState, useSelection } from '../../stores/selection'
import { dir, fakeBackend, file } from '../../test/fakeBackend'
import { initialExplorerState, useExplorer } from './explorerStore'
import { resetSearch, useSearch } from '../search/searchStore'

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }))

const TREE = {
	'': [dir('src'), file('README.md')],
	src: [file('main.ts', 'src/main.ts'), dir('lib', 'src/lib')],
	'src/lib': [file('x.ts', 'src/lib/x.ts')],
}

const tab = (path: string, dirty = false): Tab => ({
	path,
	text: dirty ? 'edited' : 'same',
	savedText: 'same',
	mtimeMs: 1000,
	status: 'ok',
})

beforeEach(() => {
	vi.clearAllMocks()
	useExplorer.setState({ ...initialExplorerState })
	useEditor.setState({ ...initialEditorState })
	useSelection.setState({ ...initialSelectionState })
})

describe('explorer store', () => {
	it('openFolder opens the project and loads the root listing', async () => {
		fakeBackend(TREE)
		await useExplorer.getState().openFolder()
		const s = useExplorer.getState()
		expect(s.project?.name).toBe('proj')
		expect(s.children[''].map((e) => e.name)).toEqual(['src', 'README.md'])
	})

	it('the UI never chooses the project root: open_project takes no path', async () => {
		const calls = fakeBackend(TREE)
		await useExplorer.getState().openFolder()
		expect(calls.find((c) => c.cmd === 'open_project')?.args).toEqual({})
	})

	it('openFolder does nothing when the dialog is cancelled', async () => {
		const calls = fakeBackend(TREE, 'proj', { cancel: true })
		useEditor.setState({ tabs: [tab('a.ts')], activePath: 'a.ts' })
		await useExplorer.getState().openFolder()
		expect(calls.map((c) => c.cmd)).toEqual(['open_project'])
		expect(useExplorer.getState().project).toBeNull()
		expect(useEditor.getState().tabs).toHaveLength(1) // tabs untouched
	})

	it('toggle loads children once and caches', async () => {
		const calls = fakeBackend(TREE)
		await useExplorer.getState().openFolder()
		await useExplorer.getState().toggle('src') // expand: loads
		await useExplorer.getState().toggle('src') // collapse
		await useExplorer.getState().toggle('src') // expand again: cached
		const listSrc = calls.filter((c) => c.cmd === 'list_dir' && c.args.rel === 'src')
		expect(listSrc).toHaveLength(1)
		expect(useExplorer.getState().expanded.has('src')).toBe(true)
	})

	it("openFolder clears the old project's search query and results", async () => {
		fakeBackend(TREE)
		await useExplorer.getState().openFolder()
		useSearch.setState({
			query: 'save',
			text: { items: [{ path: 'src/main.ts', line: 1, column: 1, text: 'save()' }], truncated: false },
		} as never)
		await useExplorer.getState().openFolder()
		const s = useSearch.getState()
		expect(s.query).toBe('')
		expect(s.text).toBeNull()
		resetSearch()
	})

	it('openFolder resets expanded state and cached children', async () => {
		fakeBackend(TREE)
		await useExplorer.getState().openFolder()
		await useExplorer.getState().toggle('src')
		await useExplorer.getState().openFolder()
		const s = useExplorer.getState()
		expect(s.expanded.size).toBe(0)
		expect(Object.keys(s.children)).toEqual([''])
	})

	it('a failed listing sets an error message and leaves the folder collapsed', async () => {
		fakeBackend({ '': [dir('gone')] }) // list_dir "gone" throws notFound
		await useExplorer.getState().openFolder()
		await useExplorer.getState().toggle('gone')
		const s = useExplorer.getState()
		expect(s.error).toMatch(/not found/i)
		expect(s.expanded.has('gone')).toBe(false)
	})
})

describe('explorer store: switching folders', () => {
	it("closes the previous project's tabs and selection when another folder opens", async () => {
		fakeBackend(TREE)
		useEditor.setState({ tabs: [tab('README.md'), tab('a.ts')], activePath: 'README.md' })
		useSelection
			.getState()
			.set({ path: 'README.md', startLine: 1, endLine: 1, text: 'x', anchor: { top: 0, left: 0, height: 20 } })
		const confirm = vi.spyOn(window, 'confirm')
		await useExplorer.getState().openFolder()
		expect(useEditor.getState()).toMatchObject({ tabs: [], activePath: null })
		expect(useSelection.getState()).toMatchObject({ current: null, target: null })
		expect(confirm).not.toHaveBeenCalled() // nothing unsaved: no prompt
		confirm.mockRestore()
	})

	it('asks before discarding unsaved edits and keeps everything if declined', async () => {
		const calls = fakeBackend(TREE)
		useEditor.setState({ tabs: [tab('README.md', true)], activePath: 'README.md' })
		const confirm = vi.spyOn(window, 'confirm').mockReturnValue(false)
		await useExplorer.getState().openFolder()
		expect(confirm).toHaveBeenCalledTimes(1)
		expect(calls).toHaveLength(0) // the folder dialog was never shown
		expect(useEditor.getState().tabs).toHaveLength(1)
		confirm.mockRestore()
	})

	it('discards unsaved edits when the user agrees', async () => {
		fakeBackend(TREE)
		useEditor.setState({ tabs: [tab('README.md', true)], activePath: 'README.md' })
		const confirm = vi.spyOn(window, 'confirm').mockReturnValue(true)
		await useExplorer.getState().openFolder()
		expect(useEditor.getState().tabs).toHaveLength(0)
		expect(useExplorer.getState().project?.name).toBe('proj')
		confirm.mockRestore()
	})
})
