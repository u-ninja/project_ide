import { create } from 'zustand'
import { api, fsErrorMessage } from '../../lib/api'
import type { SymbolUsage } from '../../types/index'

export type UsagesStatus = 'idle' | 'loading' | 'ready' | 'indexing' | 'unavailable'

interface UsagesData {
	status: UsagesStatus
	usages: SymbolUsage[]
	progress: { done: number; total: number } | null
	message: string | null
}

export interface UsageTarget {
	path: string
	startLine: number
	endLine: number
}

interface UsagesState extends UsagesData {
	load: (target: UsageTarget | null) => Promise<void>
}

const initial: UsagesData = { status: 'idle', usages: [], progress: null, message: null }

// Each load takes a number; a response that arrives after a newer load started is dropped.
let seq = 0

export const useUsages = create<UsagesState>((set) => ({
	...initial,

	load: async (target) => {
		const mine = ++seq
		if (!target) {
			set(initial)
			return
		}
		set({ status: 'loading', message: null })
		try {
			const index = await api.indexStatus()
			if (index.state === 'disabled') {
				if (mine === seq)
					set({
						...initial,
						status: 'unavailable',
						message: index.message ?? 'The code index is not available.',
					})
				return
			}
			const usages = await api.symbolUsages(target.path, target.startLine, target.endLine)
			if (mine !== seq) return
			// Still indexing and nothing found: the answer may just not be in yet, so say so instead of "no callers".
			if (index.state === 'indexing' && usages.length === 0) {
				set({
					status: 'indexing',
					usages: [],
					progress: { done: index.done, total: index.total },
					message: null,
				})
			} else {
				set({ status: 'ready', usages, progress: null, message: null })
			}
		} catch (e) {
			if (mine === seq) set({ ...initial, status: 'unavailable', message: fsErrorMessage(e) })
		}
	},
}))

/** Back to the initial state and drop any in-flight lookup (used by tests). */
export function resetUsages() {
	seq++
	useUsages.setState({ ...initial })
}
