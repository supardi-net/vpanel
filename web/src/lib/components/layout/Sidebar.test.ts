import { i18n } from '#lib/i18n/index.svelte';
import { panelStore, resolveRouteRequirements } from '#lib/stores/panel.svelte';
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

	it('tracks granular per-fetch sectionLoading and pluginLoading independently', async () => {
		panelStore.sectionLoading = { ...panelStore.sectionLoading, plugins: true, services: false };
		panelStore.pluginLoading = { 'nginx-proxy': true, 'mail-suite': false };

		expect(panelStore.isLoadingPlugins).toBe(true);
		expect(panelStore.isSectionLoading('plugins')).toBe(true);
		expect(panelStore.isSectionLoading('services')).toBe(false);
		expect(panelStore.isPluginDataLoading('nginx-proxy')).toBe(true);

		render(Sidebar, { props: { desktopOpen: true, mobileOpen: false } });
		expect(screen.getByTestId('sidebar-active-plugins-skeleton')).toBeInTheDocument();

		panelStore.sectionLoading = { ...panelStore.sectionLoading, plugins: false };
		await waitFor(() => {
			expect(screen.queryByTestId('sidebar-active-plugins-skeleton')).not.toBeInTheDocument();
		});

		// Individual sidecar loading stays independent after plugin list finishes
		expect(panelStore.isPluginDataLoading('nginx-proxy')).toBe(true);
		expect(panelStore.isPluginDataLoading('mail-suite')).toBe(false);

		panelStore.pluginLoading = { ...panelStore.pluginLoading, 'nginx-proxy': false };
		expect(panelStore.isPluginDataLoading('nginx-proxy')).toBe(false);
	});

	it('maps routes strictly to only their required lazy sections and plugin sidecar', () => {
		const term = resolveRouteRequirements('/terminal');
		expect(term.sections).toEqual(['summary', 'plugins']);
		expect(term.pluginId).toBeUndefined();

		const cron = resolveRouteRequirements('/cron');
		expect(cron.sections).toEqual(['summary', 'plugins', 'cron']);
		expect(cron.sections).not.toContain('fleet');
		expect(cron.sections).not.toContain('users');

		const mail = resolveRouteRequirements('/plugins/mail-suite/mailboxes');
		expect(mail.sections).toEqual(['summary', 'plugins']);
		expect(mail.pluginId).toBe('mail-suite');
		expect(mail.includeAllActivePlugins).toBeUndefined();

		const dash = resolveRouteRequirements('/');
		expect(dash.sections).toContain('summary');
		expect(dash.sections).toContain('plugins');
		expect(dash.sections).not.toContain('cron');
		expect(dash.sections).not.toContain('fleet');
		expect(dash.sections).not.toContain('users');
		expect(dash.includeAllActivePlugins).toBeUndefined();

		const sec = resolveRouteRequirements('/security');
		expect(sec.sections).toContain('security');
		expect(sec.includeAllActivePlugins).toBe(true);
	});
});
