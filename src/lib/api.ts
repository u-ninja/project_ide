import { invoke } from '@tauri-apps/api/core'
import type { DirEntry, FileContent, FsError, ProjectInfo } from '../types/fs'
import type { IndexStatus, SearchResults, SymbolHit, SymbolUsage, TextMatch, TextOptions } from '../types/index'

// The only place the frontend talks to Rust. Paths are always relative to the open project;
// Rust enforces the boundary, so nothing here can reach outside it.
export const api = {
	// Rust shows the folder dialog and sets the root; null means the user cancelled. There is
	// deliberately no path argument: the UI must not be able to choose the project root.
	openProject: () => invoke<ProjectInfo | null>('open_project'),
	listDir: (rel: string) => invoke<DirEntry[]>('list_dir', { rel }),
	readFile: (rel: string) => invoke<FileContent>('read_file', { rel }),
	// expectedMtimeMs = the mtime seen when the file was read; null = new file or confirmed overwrite.
	writeFile: (rel: string, text: string, expectedMtimeMs: number | null) =>
		invoke<number>('write_file', { rel, text, expectedMtimeMs }),
	// Search commands report failures as plain text (e.g. an invalid regular expression).
	searchText: (query: string, opts: TextOptions) => invoke<SearchResults<TextMatch>>('search_text', { query, opts }),
	indexStatus: () => invoke<IndexStatus>('index_status'),
	symbolUsages: (relPath: string, startLine: number, endLine: number) =>
		invoke<SymbolUsage[]>('symbol_usages', { relPath, startLine, endLine }),
	searchSymbols: (query: string) => invoke<SearchResults<SymbolHit>>('search_symbols', { query }),
}

export function isFsError(e: unknown): e is FsError {
	return typeof e === 'object' && e !== null && typeof (e as { kind?: unknown }).kind === 'string'
}

export function fsErrorMessage(e: unknown): string {
	if (typeof e === 'string') return e
	if (!isFsError(e)) return e instanceof Error ? e.message : 'Something went wrong'
	switch (e.kind) {
		case 'noProject':
			return 'No folder is open'
		case 'outsideProject':
			return 'That path is outside the project'
		case 'notFound':
			return 'File not found'
		case 'notText':
			return "This file is not text, so it can't be opened here"
		case 'tooLarge':
			return `This file is too large to open (${(e.detail.bytes / 1024 / 1024).toFixed(1)} MB)`
		case 'stale':
			return 'The file changed on disk'
		case 'io':
			return e.detail
	}
}
