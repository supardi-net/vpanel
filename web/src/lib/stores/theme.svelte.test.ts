import { beforeEach, describe, expect, it } from 'vitest';
import { themeStore } from './theme.svelte';

describe('themeStore — Modern Web Guidance dark-mode-toggle', () => {
	beforeEach(() => {
		localStorage.clear();
		document.head.innerHTML = '<meta name="color-scheme" content="light dark" />';
		themeStore.systemScheme = 'dark';
		themeStore.setPreference('system');
	});

	it('mengikuti preferensi sistem secara default tanpa menulis localStorage', () => {
		expect(themeStore.preference).toBe('system');
		expect(themeStore.resolved).toBe('dark');
		expect(localStorage.getItem('vpanel:color-scheme')).toBeNull();
		expect(document.querySelector('meta[name="color-scheme"]')?.getAttribute('content')).toBe(
			'light dark'
		);
	});

	it('toggleQuick menyimpan override saat berbeda dari OS, lalu revert ke system saat diklik lagi', () => {
		// OS = dark -> toggleQuick ke light (berbeda dari OS, simpan "light")
		themeStore.toggleQuick();
		expect(themeStore.preference).toBe('light');
		expect(themeStore.resolved).toBe('light');
		expect(localStorage.getItem('vpanel:color-scheme')).toBe('light');
		expect(document.querySelector('meta[name="color-scheme"]')?.getAttribute('content')).toBe(
			'light'
		);

		// Toggle lagi -> target = dark (cocok dengan OS), maka hapus storage & revert ke system
		themeStore.toggleQuick();
		expect(themeStore.preference).toBe('system');
		expect(themeStore.resolved).toBe('dark');
		expect(localStorage.getItem('vpanel:color-scheme')).toBeNull();
		expect(document.querySelector('meta[name="color-scheme"]')?.getAttribute('content')).toBe(
			'light dark'
		);
	});
});
