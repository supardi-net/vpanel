import { i18n } from '#lib/i18n/index.svelte';
import { panelStore } from '#lib/stores/panel.svelte';
import { fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import FilesPage from './+page.svelte';

describe('File Manager Page (Live Mode Regression)', () => {
	beforeEach(() => {
		localStorage.clear();
		i18n.setLocale('en');
		panelStore.init();
		panelStore.resetDemoState();
		panelStore.backendMode = 'mock';
		panelStore.liveApiBase = null;
	});

	afterEach(() => {
		panelStore.backendMode = 'mock';
		panelStore.liveApiBase = null;
		vi.restoreAllMocks();
	});

	it('stays inside clicked subfolder in live mode even when metrics updates mutate servers', async () => {
		const fetchMock = vi.spyOn(globalThis, 'fetch').mockImplementation(async (input) => {
			const url = typeof input === 'string' ? input : input.toString();
			const parsed = new URL(url, 'http://localhost');
			const targetPath = parsed.searchParams.get('path') ?? '';

			if (targetPath === '/srv/vpanel-sandbox/sites') {
				return new Response(
					JSON.stringify({
						root: '/srv/vpanel-sandbox',
						path: '/srv/vpanel-sandbox/sites',
						entries: [
							{
								name: 'tokobagus.test',
								path: '/srv/vpanel-sandbox/sites/tokobagus.test',
								parent: '/srv/vpanel-sandbox/sites',
								type: 'dir',
								sizeBytes: 4096,
								permissions: 'drwxr-xr-x',
								owner: 'root:root',
								modifiedAt: '2026-12-29 10:00'
							}
						]
					}),
					{ status: 200, headers: { 'Content-Type': 'application/json' } }
				);
			}

			return new Response(
				JSON.stringify({
					root: '/srv/vpanel-sandbox',
					path: '/srv/vpanel-sandbox',
					entries: [
						{
							name: 'sites',
							path: '/srv/vpanel-sandbox/sites',
							parent: '/srv/vpanel-sandbox',
							type: 'dir',
							sizeBytes: 4096,
							permissions: 'drwxr-xr-x',
							owner: 'root:root',
							modifiedAt: '2026-12-29 10:00'
						}
					]
				}),
				{ status: 200, headers: { 'Content-Type': 'application/json' } }
			);
		});

		panelStore.backendMode = 'live';
		panelStore.liveApiBase = 'http://127.0.0.1:8443';

		render(FilesPage);

		// Initial load fetches root once
		const sitesBtn = await screen.findByRole('button', { name: 'sites' });
		expect(screen.getByRole('button', { name: 'Up one directory' })).toBeDisabled();
		expect(fetchMock).toHaveBeenCalledTimes(1);

		// Click into subfolder "sites"
		await fireEvent.click(sitesBtn);
		expect(await screen.findByRole('button', { name: 'tokobagus.test' })).toBeInTheDocument();
		expect(screen.getByRole('button', { name: 'Up one directory' })).not.toBeDisabled();
		expect(fetchMock).toHaveBeenCalledTimes(2);

		// Simulate live WebSocket metrics ticks mutating server state (must NOT reset File Manager back to root!)
		panelStore.servers[0].metrics = {
			...panelStore.servers[0].metrics,
			cpuPercent: 42
		};
		panelStore.servers = [...panelStore.servers];

		await waitFor(() => {
			expect(screen.getByRole('button', { name: 'tokobagus.test' })).toBeInTheDocument();
		});
		expect(fetchMock).toHaveBeenCalledTimes(2);
	});
});
