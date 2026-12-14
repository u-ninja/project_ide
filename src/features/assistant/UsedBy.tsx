import { useEditor } from '../editor/editorStore'
import { useUsages } from './usagesStore'
import type { UsageConfidence, UsageRef } from '../../types/index'

const BADGE: Record<UsageConfidence, string> = { sameFile: 'same file', viaImport: 'via import', byName: 'name match' }

function Row({ r }: { r: UsageRef }) {
	const openFileAt = useEditor((s) => s.openFileAt)
	return (
		<div className='flex flex-col'>
			<button
				type='button'
				onClick={() => void openFileAt(r.relPath, r.line)}
				className='flex w-full items-baseline gap-2 rounded-[4px] border-0 bg-transparent px-2 py-[3px] text-left text-text hover:bg-hover'>
				<span className='w-8 flex-none text-right text-faint tabular-nums'>{r.line}</span>
				<span className='min-w-0 flex-1 truncate font-mono text-[12px]'>{r.caller ?? '(module level)'}</span>
				<span
					className={`flex-none rounded-ctl border px-1.5 text-micro ${r.confidence === 'byName' ? 'border-warn text-warn' : 'border-line text-muted'}`}>
					{BADGE[r.confidence]}
				</span>
			</button>
			{r.confidence === 'byName' && (
				<p className='m-0 pb-1 pl-12 pr-2 text-micro text-muted'>
					Matched by name only. Could be: {r.candidates.join(', ')}
				</p>
			)}
		</div>
	)
}

// Who in this project uses the code selected in the editor, from the persisted index.
export function UsedBy() {
	const { status, usages, progress, message } = useUsages()

	return (
		<section
			aria-label='Used by'
			className='flex flex-col gap-2'>
			<h3 className='m-0 text-micro font-medium uppercase tracking-[0.8px] text-muted'>Used by</h3>
			{status === 'loading' && <p className='m-0 text-ui text-muted'>Looking up usages…</p>}
			{status === 'indexing' && (
				<p
					role='status'
					className='m-0 text-ui text-muted'>
					Indexing the project… {progress ? `${progress.done} of ${progress.total} files` : ''}. Usages appear
					when it finishes.
				</p>
			)}
			{status === 'unavailable' && (
				<p
					role='alert'
					className='m-0 text-ui text-remove'>
					{message ?? 'The code index is not available.'}
				</p>
			)}
			{status === 'ready' && usages.length === 0 && (
				<p className='m-0 text-ui text-muted'>
					No function, class or type is declared in the selection, so there is nothing to look up.
				</p>
			)}
			{status === 'ready' &&
				usages.map((u) => {
					const byFile = new Map<string, UsageRef[]>()
					for (const r of u.usedBy) byFile.set(r.relPath, [...(byFile.get(r.relPath) ?? []), r])
					return (
						<div
							key={`${u.name}:${u.line}`}
							className='flex flex-col gap-1 rounded-ctl border border-line p-2'>
							<h4 className='m-0 flex items-baseline gap-2 text-ui font-medium text-strong'>
								{u.name}
								<span className='text-micro font-normal text-muted'>{u.kind}</span>
							</h4>
							{u.usedBy.length === 0 ? (
								<p className='m-0 text-ui text-muted'>Nothing in this project calls it.</p>
							) : (
								Array.from(byFile.entries()).map(([file, refs]) => (
									<div key={file}>
										<h5 className='m-0 truncate px-2 py-0.5 text-ui font-medium text-text'>
											{file}
										</h5>
										{refs.map((r) => (
											<Row
												key={`${r.line}:${r.caller}`}
												r={r}
											/>
										))}
									</div>
								))
							)}
							{u.importedBy.length > 0 && (
								<p className='m-0 text-micro text-muted'>
									Imported by {u.importedBy.length} {u.importedBy.length === 1 ? 'file' : 'files'}
								</p>
							)}
						</div>
					)
				})}
		</section>
	)
}
