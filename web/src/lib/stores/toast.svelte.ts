export type ToastTone = 'ok' | 'info' | 'warn' | 'danger';

export interface ToastItem {
	id: string;
	title: string;
	description?: string;
	tone: ToastTone;
	createdAt: number;
}

class ToastStore {
	items = $state<ToastItem[]>([]);
	liveAnnouncement = $state('');
	private timers = new Map<string, ReturnType<typeof setTimeout>>();

	push(title: string, options: { description?: string; tone?: ToastTone; durationMs?: number } = {}) {
		const id = `toast-${Date.now()}-${Math.random().toString(36).slice(2, 7)}`;
		const item: ToastItem = {
			id,
			title,
			description: options.description,
			tone: options.tone ?? 'info',
			createdAt: Date.now()
		};

		this.items = [item, ...this.items].slice(0, 4);

		const announceText = options.description ? `${title}. ${options.description}` : title;
		this.announce(announceText);

		const duration = options.durationMs ?? 4500;
		if (duration > 0) {
			this.scheduleDismiss(id, duration);
		}
		return id;
	}

	private announce(text: string) {
		if (typeof document !== 'undefined') {
			const doc = document as Document & { ariaNotify?: (message: string) => void };
			if (typeof doc.ariaNotify === 'function') {
				doc.ariaNotify(text);
				return;
			}
		}
		this.liveAnnouncement = '';
		queueMicrotask(() => {
			this.liveAnnouncement = text;
		});
	}

	scheduleDismiss(id: string, ms = 4500) {
		this.clearTimer(id);
		const timer = setTimeout(() => {
			this.dismiss(id);
		}, ms);
		this.timers.set(id, timer);
	}

	pauseDismiss(id: string) {
		this.clearTimer(id);
	}

	dismiss(id: string) {
		this.clearTimer(id);
		this.items = this.items.filter((t) => t.id !== id);
	}

	private clearTimer(id: string) {
		const existing = this.timers.get(id);
		if (existing) {
			clearTimeout(existing);
			this.timers.delete(id);
		}
	}
}

export const toastStore = new ToastStore();
