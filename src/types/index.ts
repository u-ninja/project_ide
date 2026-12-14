// Mirrors the Rust types in src-tauri/src/code_index (serde camelCase).
export type SymbolKind = 'function' | 'class' | 'method' | 'interface' | 'typeAlias' | 'enum' | 'variable' | 'component'

export interface TextOptions {
	regex: boolean
	caseSensitive: boolean
}

/** One matching line. `column` is 1-based; `matchStart`/`matchLen` locate the match in `preview`. */
export interface TextMatch {
	relPath: string
	line: number
	column: number
	preview: string
	matchStart: number
	matchLen: number
}

export interface SymbolHit {
	name: string
	kind: SymbolKind
	relPath: string
	line: number
}

export interface SearchResults<T> {
	items: T[]
	truncated: boolean
}

export type UsageConfidence = 'sameFile' | 'viaImport' | 'byName'

export interface UsageRef {
	relPath: string
	line: number
	caller: string | null
	confidence: UsageConfidence
	/** For byName: every file that declares a symbol with this name. */
	candidates: string[]
}

export interface SymbolUsage {
	name: string
	kind: SymbolKind
	line: number
	usedBy: UsageRef[]
	/** [path, line] of each import of the symbol's file. */
	importedBy: [string, number][]
}

export interface IndexStatus {
	state: 'idle' | 'indexing' | 'ready' | 'disabled'
	root: string | null
	done: number
	total: number
	files: number
	symbols: number
	message: string | null
}
