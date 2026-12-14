import { useEffect } from 'react'
import type { Mode } from '../../stores/selection'
import { UsedBy } from './UsedBy'
import { useUsages } from './usagesStore'

interface Props {
	mode: Mode
	target: { path: string; startLine: number; endLine: number; text: string } | null
}

const TITLE: Record<Mode, string> = { explain: 'Explain', edit: 'Edit selection', ask: 'Ask' }
const LATER: Record<Mode, string> = {
	explain: 'AI explanations arrive in a later phase. This is the code they will be grounded in.',
	edit: 'AI edits arrive in a later phase. You will review each change as a diff before it is applied.',
	ask: 'AI answers arrive in a later phase.',
}

const range = (a: number, b: number) => (a === b ? `line ${a}` : `lines ${a}–${b}`)

// Shows exactly what was selected, so a later explanation is visibly grounded in real code.
export function ExplainView({ mode, target }: Props) {
	const path = target?.path
	const startLine = target?.startLine
	const endLine = target?.endLine
	const wantsUsages = mode === 'explain' && path !== undefined && startLine !== undefined && endLine !== undefined
	// Look up who uses the selected code when the pinned target changes (Explain only).
	useEffect(() => {
		void useUsages.getState().load(wantsUsages ? { path, startLine, endLine } : null)
	}, [wantsUsages, path, startLine, endLine])

	if (!target) {
		return (
			<div className='flex h-full items-center justify-center p-6 text-center text-ui text-muted'>
				Select code in the editor, then choose Explain.
			</div>
		)
	}
	return (
		<div className='flex flex-col gap-3.5 p-3.5'>
			<h2 className='m-0 text-micro font-medium uppercase tracking-[0.8px] text-muted'>{TITLE[mode]}</h2>
			<div className='flex items-center gap-2 rounded-ctl border border-line bg-raised px-2 py-1.5 font-mono text-[11.5px] text-text'>
				<span
					aria-hidden='true'
					className='h-3.5 w-[3px] rounded-sm bg-accent'
				/>
				<span className='truncate'>{target.path}</span>
				<span className='text-muted'>·</span>
				<span className='flex-none text-muted'>{range(target.startLine, target.endLine)}</span>
			</div>
			<pre
				data-testid='selected-code'
				className='m-0 max-h-72 overflow-auto rounded-ctl border border-line bg-canvas p-2.5 font-mono text-[12px] leading-[18px] text-strong'>
				{target.text}
			</pre>
			<p
				role='status'
				className='m-0 text-ui leading-[18px] text-muted'>
				{LATER[mode]}
			</p>
			{mode === 'explain' && <UsedBy />}
		</div>
	)
}
