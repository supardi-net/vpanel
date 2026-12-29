import type { LiveMetrics, SystemSummary } from './types';

export interface BackendHealth {
	status: string;
	server: string;
	role: string;
	version: string;
	uiEmbedded: boolean;
	hostname: string;
	uptimeSeconds: number;
}

/**
 * Resolves the Rust daemon API base URL.
 * - In production SPA builds (`web/build/` embedded inside `vpaneld`), uses same-origin (`""`).
 * - In Vite dev mode, only enables live backend if `VITE_VPANEL_API_URL` is set so standalone mock dev stays 404-free.
 */
export function resolveLiveApiBase(): string | null {
	if (typeof window === 'undefined') return null;
	const configured = (import.meta.env.VITE_VPANEL_API_URL as string | undefined)?.trim();
	if (configured) {
		return configured.replace(/\/+$/, '');
	}
	if (import.meta.env.PROD) {
		return '';
	}
	return null;
}

export async function probeLiveBackend(base: string): Promise<BackendHealth | null> {
	try {
		const res = await fetch(`${base}/api/v1/health`, {
			headers: { Accept: 'application/json' }
		});
		if (!res.ok) return null;
		const data = (await res.json()) as BackendHealth;
		if (data?.status === 'ok' && typeof data.server === 'string') {
			return data;
		}
		return null;
	} catch {
		return null;
	}
}

export async function fetchLiveSystemSummary(base: string): Promise<SystemSummary | null> {
	try {
		const res = await fetch(`${base}/api/v1/system/summary`, {
			headers: { Accept: 'application/json' }
		});
		if (!res.ok) return null;
		return (await res.json()) as SystemSummary;
	} catch {
		return null;
	}
}

export function connectLiveMetricsWs(
	base: string,
	onMetrics: (metrics: LiveMetrics) => void,
	onDisconnect?: () => void
): WebSocket | null {
	if (typeof window === 'undefined' || typeof WebSocket === 'undefined') return null;
	try {
		const wsUrl = base
			? `${base.replace(/^http/i, 'ws')}/ws/v1/system/metrics`
			: `${window.location.protocol === 'https:' ? 'wss:' : 'ws:'}//${window.location.host}/ws/v1/system/metrics`;
		const ws = new WebSocket(wsUrl);
		ws.onmessage = (event) => {
			try {
				const parsed = JSON.parse(String(event.data)) as LiveMetrics;
				if (parsed && typeof parsed.cpuPercent === 'number') {
					onMetrics(parsed);
				}
			} catch {
				// ignore malformed frame
			}
		};
		ws.onclose = () => onDisconnect?.();
		return ws;
	} catch {
		return null;
	}
}
