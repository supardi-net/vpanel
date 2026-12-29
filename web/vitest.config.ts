import { svelte } from '@sveltejs/vite-plugin-svelte';
import { svelteTesting } from '@testing-library/svelte/vite';
import { resolve } from 'node:path';
import { defineConfig } from 'vitest/config';

export default defineConfig({
	plugins: [svelte(), svelteTesting()],
	resolve: {
		alias: {
			'#lib': resolve(import.meta.dirname, 'src/lib'),
			'$app/state': resolve(import.meta.dirname, 'src/test/app-state-mock.ts'),
			'@lucide/svelte': resolve(import.meta.dirname, 'src/test/lucide-mock.ts')
		}
	},
	test: {
		environment: 'happy-dom',
		setupFiles: ['./src/test/setup.ts'],
		include: ['src/**/*.{test,spec}.{js,ts}'],
		clearMocks: true
	}
});
