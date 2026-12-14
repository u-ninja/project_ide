import type { ReactNode } from 'react'

// 20px stroke icons from the mockup. Decorative: the parent button carries the label.
function Icon({ children }: { children: ReactNode }) {
	return (
		<svg
			width='20'
			height='20'
			viewBox='0 0 24 24'
			fill='none'
			stroke='currentColor'
			strokeWidth='1.5'
			aria-hidden='true'>
			{children}
		</svg>
	)
}

export const FilesIcon = () => (
	<Icon>
		<path d='M6 3h8l4 4v14H6z' />
		<path d='M14 3v4h4' />
	</Icon>
)
export const SearchIcon = () => (
	<Icon>
		<circle
			cx='11'
			cy='11'
			r='6'
		/>
		<path d='M20 20l-4.5-4.5' />
	</Icon>
)
export const ArchitectureIcon = () => (
	<Icon>
		<circle
			cx='6'
			cy='6'
			r='2.5'
		/>
		<circle
			cx='18'
			cy='8'
			r='2.5'
		/>
		<circle
			cx='12'
			cy='18'
			r='2.5'
		/>
		<path d='M8 7l8 1M7 8l4 8M17 10l-4 6' />
	</Icon>
)
export const GitIcon = () => (
	<Icon>
		<circle
			cx='7'
			cy='6'
			r='2'
		/>
		<circle
			cx='7'
			cy='18'
			r='2'
		/>
		<circle
			cx='17'
			cy='9'
			r='2'
		/>
		<path d='M7 8v8M17 11c0 4-6 3-10 5' />
	</Icon>
)
export const ExtensionsIcon = () => (
	<Icon>
		<rect
			x='4'
			y='4'
			width='7'
			height='7'
		/>
		<rect
			x='13'
			y='4'
			width='7'
			height='7'
		/>
		<rect
			x='4'
			y='13'
			width='7'
			height='7'
		/>
		<rect
			x='13'
			y='13'
			width='7'
			height='7'
		/>
	</Icon>
)
