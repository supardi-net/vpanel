import { beforeEach, describe, expect, it } from 'vitest';
import { DEFAULT_LOCALE, i18n, t } from './index.svelte';

describe('i18n store — English default & multilingual switching', () => {
	beforeEach(() => {
		localStorage.clear();
		i18n.setLocale(DEFAULT_LOCALE);
	});

	it('defaults to English (en) and updates <html lang>', () => {
		expect(i18n.locale).toBe('en');
		expect(document.documentElement.lang).toBe('en');
		expect(t('nav.overview')).toBe('Overview');
		expect(t('nav.activePlugins', { count: 2 })).toBe('Active Plugins (2)');
	});

	it('switches cleanly to Indonesian (id) and persists in localStorage', () => {
		i18n.setLocale('id');
		expect(i18n.locale).toBe('id');
		expect(document.documentElement.lang).toBe('id');
		expect(localStorage.getItem('vpanel:locale')).toBe('id');
		expect(t('nav.overview')).toBe('Ringkasan');
		expect(t('nav.activePlugins', { count: 2 })).toBe('Plugin Aktif (2)');

		i18n.cycleLocale();
		expect(i18n.locale).toBe('en');
		expect(t('nav.overview')).toBe('Overview');
	});
});
