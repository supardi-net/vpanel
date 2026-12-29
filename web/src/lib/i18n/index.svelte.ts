import { en, type TranslationKey } from './en';
import { id } from './id';

export type Locale = 'en' | 'id';
export type { TranslationKey };

export interface LocaleOption {
	code: Locale;
	label: string;
	nativeLabel: string;
	short: string;
}

export const DEFAULT_LOCALE: Locale = 'en';

export const LOCALES: readonly LocaleOption[] = [
	{ code: 'en', label: 'English (Default)', nativeLabel: 'English', short: 'EN' },
	{ code: 'id', label: 'Indonesian', nativeLabel: 'Bahasa Indonesia', short: 'ID' }
] as const;

const dictionaries: Record<Locale, Record<TranslationKey, string>> = {
	en,
	id
};

const STORAGE_KEY = 'vpanel:locale';

function readStoredLocale(): Locale {
	if (typeof window === 'undefined') return DEFAULT_LOCALE;
	try {
		const raw = localStorage.getItem(STORAGE_KEY);
		if (raw === 'en' || raw === 'id') return raw;
	} catch {
		// Ignore storage restrictions
	}
	return DEFAULT_LOCALE;
}

function syncHtmlLang(locale: Locale) {
	if (typeof document !== 'undefined') {
		document.documentElement.lang = locale;
	}
}

class I18nStore {
	locale = $state<Locale>(DEFAULT_LOCALE);
	private initialized = false;

	init() {
		if (this.initialized || typeof window === 'undefined') return;
		this.initialized = true;

		this.locale = readStoredLocale();
		syncHtmlLang(this.locale);

		window.addEventListener('storage', (e) => {
			if (e.key === STORAGE_KEY) {
				this.locale = e.newValue === 'en' || e.newValue === 'id' ? e.newValue : DEFAULT_LOCALE;
				syncHtmlLang(this.locale);
			}
		});
	}

	setLocale(next: Locale) {
		this.locale = next;
		syncHtmlLang(next);
		if (typeof window === 'undefined') return;
		try {
			localStorage.setItem(STORAGE_KEY, next);
		} catch {
			// Still applied in memory
		}
	}

	cycleLocale() {
		const idx = LOCALES.findIndex((l) => l.code === this.locale);
		const next = LOCALES[(idx + 1) % LOCALES.length]?.code ?? DEFAULT_LOCALE;
		this.setLocale(next);
	}

	t(key: TranslationKey, params?: Record<string, string | number>): string {
		const dict = dictionaries[this.locale] ?? dictionaries[DEFAULT_LOCALE];
		let template: string = dict[key] ?? dictionaries[DEFAULT_LOCALE][key] ?? key;
		if (params) {
			for (const [k, v] of Object.entries(params)) {
				template = template.replaceAll(`{${k}}`, String(v));
			}
		}
		return template;
	}
}

export const i18n = new I18nStore();
export const t = (key: TranslationKey, params?: Record<string, string | number>) =>
	i18n.t(key, params);
