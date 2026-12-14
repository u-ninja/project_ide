import { create } from 'zustand'
import { api, fsErrorMessage } from '../../lib/api'
import type { DirEntry, ProjectInfo } from '../../types/fs'
import { isDirty, useEditor } from '../editor/editorStore'
import { resetSearch } from '../search/searchStore'

interface ExplorerData {
	project: ProjectInfo | null
	/** Folder listings keyed by relative path; "" is the project root. Loaded lazily, cached. */
	children: Record<string, DirEntry[]>
	expanded: Set<string>
	error: string | null
}

interface ExplorerState extends ExplorerData {
	openFolder: () => Promise<void>
	toggle: (rel: string) => Promise<void>
}

export const initialExplorerState: ExplorerData = {
	project: null,
	children: {},
	expanded: new Set(),
	error: null,
}

export const useExplorer = create<ExplorerState>((set, get) => ({
	...initialExplorerState,

	openFolder: async () => {
		// Tabs are keyed by path relative to the project, so the old project's tabs must not
		// survive into the new one (saving a same-named README would offer to overwrite the new
		// project's file with the old text). Ask before throwing away unsaved edits.
		const unsaved = useEditor.getState().tabs.filter(isDirty).length
		if (
			unsaved > 0 &&
			!window.confirm(`Opening another folder will discard unsaved changes in ${unsaved} file(s). Continue?`)
		) {
			return
		}
		try {
			// Rust shows the native folder dialog and sets the project root itself: the UI cannot
			// point the backend at an arbitrary path. null = the user cancelled.
			const project = await api.openProject()
			if (!project) return
			useEditor.getState().closeAll()
			// Search hits are relative paths too: an old hit would open the same path in the new
			// project. resetSearch also drops a search still in flight.
			resetSearch()
			const root = await api.listDir('')
			set({ project, children: { '': root }, expanded: new Set(), error: null })
		} catch (e) {
			set({ error: fsErrorMessage(e) })
		}
	},

	toggle: async (rel) => {
		const { expanded, children } = get()
		if (expanded.has(rel)) {
			const next = new Set(expanded)
			next.delete(rel)
			set({ expanded: next })
			return
		}
		try {
			if (!children[rel]) {
				const entries = await api.listDir(rel)
				set((s) => ({ children: { ...s.children, [rel]: entries } }))
			}
			set((s) => ({ expanded: new Set(s.expanded).add(rel), error: null }))
		} catch (e) {
			set({ error: fsErrorMessage(e) })
		}
	},
}))

export interface Row {
	entry: DirEntry
	depth: number
}

/** Flattens the loaded tree into the rows currently visible (expanded folders only). */
export function visibleRows(children: Record<string, DirEntry[]>, expanded: Set<string>): Row[] {
	const out: Row[] = []
	const walk = (rel: string, depth: number) => {
		for (const entry of children[rel] ?? []) {
			out.push({ entry, depth })
			if (entry.isDir && expanded.has(entry.relPath)) walk(entry.relPath, depth + 1)
		}
	}
	walk('', 0)
	return out
}
