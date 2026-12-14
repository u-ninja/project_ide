import { render, screen } from '@testing-library/react'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { resetUsages, useUsages } from './usagesStore'

vi.mock('@tauri-apps/api/core', () => ({
	invoke: vi.fn(async (cmd: string) => (cmd === 'index_status' ? { state: 'ready' } : [])),
}))
beforeEach(() => resetUsages())
import { ExplainView } from './ExplainView'

const target = { path: 'src/auth.ts', startLine: 18, endLine: 22, text: 'sign({ sub: user.id })' }

describe('ExplainView', () => {
	it('shows the path, line range and text of the selection', () => {
		render(
			<ExplainView
				mode='explain'
				target={target}
			/>,
		)
		expect(screen.getByText('src/auth.ts')).toBeInTheDocument()
		expect(screen.getByText('lines 18–22')).toBeInTheDocument()
		expect(screen.getByText('sign({ sub: user.id })')).toBeInTheDocument()
	})

	it('says a single line is one line', () => {
		render(
			<ExplainView
				mode='explain'
				target={{ ...target, startLine: 7, endLine: 7 }}
			/>,
		)
		expect(screen.getByText('line 7')).toBeInTheDocument()
	})

	it('is honest that the AI part is not built yet', () => {
		render(
			<ExplainView
				mode='explain'
				target={target}
			/>,
		)
		expect(screen.getByRole('status')).toHaveTextContent(/later phase/i)
	})

	it('titles the view by mode', () => {
		const { rerender } = render(
			<ExplainView
				mode='explain'
				target={target}
			/>,
		)
		expect(screen.getByRole('heading', { name: 'Explain' })).toBeInTheDocument()
		rerender(
			<ExplainView
				mode='edit'
				target={target}
			/>,
		)
		expect(screen.getByRole('heading', { name: 'Edit selection' })).toBeInTheDocument()
	})

	it('shows a hint when nothing is selected', () => {
		render(
			<ExplainView
				mode='explain'
				target={null}
			/>,
		)
		expect(screen.getByText(/select code in the editor/i)).toBeInTheDocument()
	})

	it('scrolls long selections instead of growing the panel', () => {
		render(
			<ExplainView
				mode='explain'
				target={{ ...target, text: 'x\n'.repeat(500) }}
			/>,
		)
		expect(screen.getByTestId('selected-code')).toHaveClass('overflow-auto')
	})

	it('looks up who uses the selected code, but only in Explain mode', async () => {
		const { rerender } = render(
			<ExplainView
				mode='explain'
				target={target}
			/>,
		)
		expect(await screen.findByText(/no function, class or type is declared/i)).toBeInTheDocument()
		rerender(
			<ExplainView
				mode='edit'
				target={target}
			/>,
		)
		expect(screen.queryByText(/no function, class or type is declared/i)).toBeNull()
		expect(useUsages.getState().status).toBeDefined()
	})
})
