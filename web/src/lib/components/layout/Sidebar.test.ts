import { i18n } from '#lib/i18n/index.svelte';
import { panelStore } from '#lib/stores/panel.svelte';
import { render, screen, waitFor } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import Sidebar from './Sidebar.svelte';

describe('Sidebar Active Plugins Skeleton', () => {
	beforeEach(() => {
		localStorage.clear();
		i18n.setLocale('en');
		panelStore.init();
		panelStore.resetDemoState();
		panelStore.isLoadingNode = false;
		panelStore.isHydratingLive = false;
	});

	afterEach(() => {
		panelStore.isLoadingNode = false;
		panelStore.isHydratingLive = false;
	});

	it('renders accessible skeleton placeholders while hydrating live plugins or switching nodes', async () => {
		panelStore.isHydratingLive = true;
		render(Sidebar, { props: { desktopOpen: true, mobileOpen: false } });

		const skeleton = screen.getByTestId('sidebar-active-plugins-skeleton');
		expect(skeleton).toBeInTheDocument();
		expect(skeleton).toHaveAttribute('aria-busy', 'true');
		expect(skeleton).toHaveAttribute('aria-hidden', 'true');
		expect(screen.getByTestId('sidebar-plugins-status')).toHaveTextContent(
			/Loading active plugins/i
		);

		panelStore.isHydratingLive = false;
		await waitFor(() => {
			expect(screen.queryByTestId('sidebar-active-plugins-skeleton')).not.toBeInTheDocument();
		});
		expect(screen.getByTestId('sidebar-plugins-status')).toHaveTextContent('');
	});
});
