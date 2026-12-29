export type ConfirmMode = 'click' | 'hold';
export type ConfirmTone = 'danger' | 'warn';

export interface ConfirmOptions {
	title: string;
	description: string;
	/** Optional highlighted target identifier (domain, DB name, path, container, rule) */
	target?: string;
	/** Optional irreversible/crucial consequence warning box */
	consequence?: string;
	/** Custom label for the confirm action button */
	confirmLabel?: string;
	/** Custom label for the cancel button */
	cancelLabel?: string;
	/** Visual severity tone (default: 'danger') */
	tone?: ConfirmTone;
	/**
	 * 'click' — standard confirmation modal (Cancel autofocus + Confirm click).
	 * 'hold'  — crucial confirmation requiring press-and-hold (pointer or Space/Enter).
	 */
	mode?: ConfirmMode;
	/** Hold duration in milliseconds when mode === 'hold' (default: 1800ms) */
	holdDurationMs?: number;
}

export interface ActiveConfirmRequest extends ConfirmOptions {
	id: number;
	tone: ConfirmTone;
	mode: ConfirmMode;
	holdDurationMs: number;
}

class ConfirmStore {
	active = $state<ActiveConfirmRequest | null>(null);
	private nextId = 1;
	private pendingResolver: ((confirmed: boolean) => void) | null = null;

	ask(options: ConfirmOptions): Promise<boolean> {
		// Gracefully cancel any stale request so no caller awaits forever
		if (this.pendingResolver) {
			const prev = this.pendingResolver;
			this.pendingResolver = null;
			prev(false);
		}

		return new Promise<boolean>((resolve) => {
			this.pendingResolver = resolve;
			this.active = {
				...options,
				id: this.nextId++,
				tone: options.tone ?? 'danger',
				mode: options.mode ?? 'click',
				holdDurationMs: options.holdDurationMs ?? 1800
			};
		});
	}

	resolve(confirmed: boolean) {
		const resolver = this.pendingResolver;
		this.pendingResolver = null;
		this.active = null;
		resolver?.(confirmed);
	}
}

export const confirmStore = new ConfirmStore();
