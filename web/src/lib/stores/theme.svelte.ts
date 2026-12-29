export type ThemePreference = 'system' | 'light' | 'dark';
export type ResolvedTheme = 'light' | 'dark';

const STORAGE_KEY = 'vpanel:color-scheme';

function readStoredPreference(): ThemePreference {
	if (typeof window === 'undefined') return 'system';
	try {
		const raw = localStorage.getItem(STORAGE_KEY);
		if (raw === 'light' || raw === 'dark') return raw;
	} catch {
		// Ignore storage access errors
	}
	return 'system';
}

function getSystemScheme(): ResolvedTheme {
	if (typeof window === 'undefined') return 'dark';
	return window.matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light';
}

function syncMetaTag(pref: ThemePreference) {
	if (typeof document === 'undefined') return;
	const meta = document.querySelector('meta[name="color-scheme"]');
	if (meta) {
		meta.setAttribute('content', pref === 'system' ? 'light dark' : pref);
	}
}

class ThemeStore {
	preference = $state<ThemePreference>('system');
	systemScheme = $state<ResolvedTheme>('dark');

	resolved = $derived<ResolvedTheme>(
		this.preference === 'system' ? this.systemScheme : this.preference
	);

	private initialized = false;

	init() {
		if (this.initialized || typeof window === 'undefined') return;
		this.initialized = true;

		this.systemScheme = getSystemScheme();
		this.preference = readStoredPreference();
		syncMetaTag(this.preference);

		const media = window.matchMedia('(prefers-color-scheme: dark)');
		const onMediaChange = (e: MediaQueryListEvent) => {
			this.systemScheme = e.matches ? 'dark' : 'light';
		};
		media.addEventListener('change', onMediaChange);

		window.addEventListener('storage', (e) => {
			if (e.key === STORAGE_KEY) {
				this.preference = e.newValue === 'light' || e.newValue === 'dark' ? e.newValue : 'system';
				syncMetaTag(this.preference);
			}
		});
	}

	setPreference(next: ThemePreference) {
		this.preference = next;
		syncMetaTag(next);
		if (typeof window === 'undefined') return;
		try {
			if (next === 'system') {
				localStorage.removeItem(STORAGE_KEY);
			} else {
				localStorage.setItem(STORAGE_KEY, next);
			}
		} catch {
			// Still applied to page even if persistence fails
		}
	}

	/**
	 * Two-state smart toggle for header chrome:
	 * Reverts to "system" (removes stored override) when target matches OS preference.
	 */
	toggleQuick() {
		const target: ResolvedTheme = this.resolved === 'dark' ? 'light' : 'dark';
		if (target === this.systemScheme) {
			this.setPreference('system');
		} else {
			this.setPreference(target);
		}
	}
}

export const themeStore = new ThemeStore();
