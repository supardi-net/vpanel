import { i18n } from '#lib/i18n/index.svelte';
import { panelStore } from '#lib/stores/panel.svelte';
import { fireEvent, render, screen } from '@testing-library/svelte';
import { beforeEach, describe, expect, it } from 'vitest';
import PluginsPage from './+page.svelte';

describe('Plugin Marketplace Page', () => {
	beforeEach(() => {
		localStorage.clear();
		i18n.setLocale('en');
		panelStore.init();
		panelStore.resetDemoState();
	});

	it('renders the plugin catalog in English by default and filters with "mail"', async () => {
		render(PluginsPage);

		expect(screen.getByText('Plugin Marketplace & Manager')).toBeInTheDocument();
		expect(screen.getByText('Mail Server Suite')).toBeInTheDocument();
		expect(screen.getByText('PostgreSQL Studio')).toBeInTheDocument();

		const searchInput = screen.getByLabelText('Search plugins');
		await fireEvent.input(searchInput, { target: { value: 'mail' } });

		expect(screen.getByText('Mail Server Suite')).toBeInTheDocument();
		expect(screen.queryByText('PostgreSQL Studio')).not.toBeInTheDocument();
	});

	it('opens native permissions dialog when clicking Install on Mail Server Suite', async () => {
		render(PluginsPage);

		const searchInput = screen.getByLabelText('Search plugins');
		await fireEvent.input(searchInput, { target: { value: 'mail' } });

		const installBtn = screen.getByRole('button', { name: /Install/i });
		await fireEvent.click(installBtn);

		expect(screen.getByText(/System Permissions & Dependencies/i)).toBeInTheDocument();
		expect(screen.getByText(/postfix\.service/)).toBeInTheDocument();
		expect(screen.getByRole('button', { name: /Approve & Install/i })).toBeInTheDocument();
	});
});
