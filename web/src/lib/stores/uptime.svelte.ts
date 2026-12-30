import {
	checkAllLiveUptimeMonitors,
	checkLiveUptimeMonitor,
	createLiveUptimeMonitor,
	deleteLiveUptimeMonitor,
	fetchLiveUptimeState,
	testLiveUptimeAlerts,
	updateLiveUptimeAlerts,
	updateLiveUptimeMonitor,
	type UptimeMonitor,
	type UptimeState
} from '#lib/api/client';
import { panelStore } from '#lib/stores/panel.svelte';
import { toastStore } from '#lib/stores/toast.svelte';

const MOCK_STORAGE_KEY = 'vpanel_uptime_mock_v1';

function buildInitialMockState(): UptimeState {
	const now = Math.floor(Date.now() / 1000);
	const makeChecks = (baseMs: number, failIdx = -1) =>
		Array.from({ length: 24 }, (_, i) => {
			const ts = now - (23 - i) * 300;
			const d = new Date(ts * 1000);
			const ok = i !== failIdx;
			return {
				ts,
				label: `${String(d.getHours()).padStart(2, '0')}:${String(d.getMinutes()).padStart(2, '0')}`,
				ok,
				latencyMs: ok ? Math.round(baseMs + Math.sin(i * 0.7) * 12) : 0,
				statusCode: ok ? 200 : 503,
				error: ok ? undefined : 'Unexpected HTTP 503 (expected 200)'
			};
		});

	const monitors: UptimeMonitor[] = [
		{
			id: 'mon-ext-1',
			name: 'Company Landing (External)',
			kind: 'http',
			target: 'https://example.com',
			method: 'GET',
			expectedStatus: 200,
			keyword: 'Example Domain',
			intervalSecs: 60,
			timeoutSecs: 10,
			maxRetries: 2,
			ignoreTlsErrors: false,
			enabled: true,
			status: 'up',
			consecutiveFailures: 0,
			lastLatencyMs: 68,
			lastStatusCode: 200,
			lastCheckedTs: now,
			lastCheckedAt: 'Just now',
			uptime24hPct: 100,
			uptime7dPct: 99.96,
			uptime30dPct: 99.94,
			avgLatencyMs: 71,
			checks: makeChecks(68)
		},
		{
			id: 'mon-ext-2',
			name: 'Cloudflare DNS TCP 443',
			kind: 'tcp',
			target: '1.1.1.1:443',
			method: 'GET',
			expectedStatus: 200,
			keyword: '',
			intervalSecs: 60,
			timeoutSecs: 5,
			maxRetries: 2,
			ignoreTlsErrors: false,
			enabled: true,
			status: 'up',
			consecutiveFailures: 0,
			lastLatencyMs: 14,
			lastCheckedTs: now,
			lastCheckedAt: 'Just now',
			uptime24hPct: 100,
			uptime7dPct: 100,
			uptime30dPct: 99.99,
			avgLatencyMs: 15,
			checks: makeChecks(14)
		}
	];

	return {
		monitors,
		incidents: [],
		alertConfig: {
			enabled: false,
			channelType: 'telegram',
			notifyOnDown: true,
			notifyOnRecovery: true,
			hasTarget: false
		},
		summary: recomputeSummary(monitors)
	};
}

function recomputeSummary(monitors: UptimeMonitor[]): UptimeState['summary'] {
	const total = monitors.length;
	const up = monitors.filter((m) => m.status === 'up').length;
	const down = monitors.filter((m) => m.status === 'down').length;
	const paused = monitors.filter((m) => !m.enabled || m.status === 'paused').length;
	const active = monitors.filter((m) => m.enabled);
	const overallUptime24h = active.length
		? Math.round((active.reduce((a, m) => a + m.uptime24hPct, 0) / active.length) * 100) / 100
		: 100;
	const avgLatencyMs = active.length
		? Math.round(active.reduce((a, m) => a + m.avgLatencyMs, 0) / active.length)
		: 0;
	return { total, up, down, paused, overallUptime24h, avgLatencyMs };
}

function loadMockFromStorage(): UptimeState {
	if (typeof localStorage === 'undefined') return buildInitialMockState();
	try {
		const raw = localStorage.getItem(MOCK_STORAGE_KEY);
		if (raw) return JSON.parse(raw) as UptimeState;
	} catch {
		// ignore
	}
	return buildInitialMockState();
}

class UptimeStore {
	state = $state<UptimeState>(loadMockFromStorage());
	loading = $state(false);
	busyId = $state<string | null>(null);
	checkingAll = $state(false);

	private persistMock() {
		this.state = { ...this.state, summary: recomputeSummary(this.state.monitors) };
		if (typeof localStorage !== 'undefined') {
			try {
				localStorage.setItem(MOCK_STORAGE_KEY, JSON.stringify(this.state));
			} catch {
				// ignore
			}
		}
	}

	async load() {
		if (panelStore.backendMode !== 'live' || panelStore.liveApiBase === null) {
			return;
		}
		this.loading = true;
		const fresh = await fetchLiveUptimeState(panelStore.liveApiBase, panelStore.liveNodeId());
		this.loading = false;
		if (fresh) {
			this.state = fresh;
		}
	}

	async addMonitor(payload: {
		name: string;
		kind: 'http' | 'tcp';
		target: string;
		method: 'GET' | 'HEAD';
		expectedStatus: number;
		keyword: string;
		intervalSecs: number;
		timeoutSecs: number;
		maxRetries: number;
		ignoreTlsErrors: boolean;
	}): Promise<boolean> {
		if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null) {
			const res = await createLiveUptimeMonitor(
				panelStore.liveApiBase,
				payload,
				panelStore.liveNodeId()
			);
			if (!res.ok) {
				toastStore.push('Failed adding monitor', { description: res.message, tone: 'danger' });
				return false;
			}
			if (res.state) this.state = res.state;
			toastStore.push(`Added monitor ${payload.name}`, {
				description: res.monitor
					? `${res.monitor.status.toUpperCase()} (${res.monitor.lastLatencyMs} ms)`
					: payload.target,
				tone: res.monitor?.status === 'down' ? 'warn' : 'ok'
			});
			return true;
		}

		const now = Math.floor(Date.now() / 1000);
		const mon: UptimeMonitor = {
			id: `mon-${Date.now()}`,
			name: payload.name.trim(),
			kind: payload.kind,
			target: payload.target.trim(),
			method: payload.method,
			expectedStatus: payload.expectedStatus,
			keyword: payload.keyword.trim(),
			intervalSecs: payload.intervalSecs,
			timeoutSecs: payload.timeoutSecs,
			maxRetries: payload.maxRetries,
			ignoreTlsErrors: payload.ignoreTlsErrors,
			enabled: true,
			status: 'up',
			consecutiveFailures: 0,
			lastLatencyMs: 38,
			lastStatusCode: payload.kind === 'http' ? payload.expectedStatus || 200 : undefined,
			lastCheckedTs: now,
			lastCheckedAt: 'Just now',
			uptime24hPct: 100,
			uptime7dPct: 100,
			uptime30dPct: 100,
			avgLatencyMs: 38,
			checks: [
				{
					ts: now,
					label: 'Now',
					ok: true,
					latencyMs: 38,
					statusCode: payload.kind === 'http' ? payload.expectedStatus || 200 : undefined
				}
			]
		};
		this.state = { ...this.state, monitors: [mon, ...this.state.monitors] };
		this.persistMock();
		toastStore.push(`Added monitor ${mon.name}`, { description: mon.target, tone: 'ok' });
		return true;
	}

	async toggleMonitor(mon: UptimeMonitor) {
		const nextEnabled = !mon.enabled;
		if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null) {
			this.busyId = mon.id;
			const res = await updateLiveUptimeMonitor(
				panelStore.liveApiBase,
				mon.id,
				{ enabled: nextEnabled },
				panelStore.liveNodeId()
			);
			this.busyId = null;
			if (!res.ok) {
				toastStore.push('Update failed', { description: res.message, tone: 'danger' });
				return;
			}
			if (res.state) this.state = res.state;
			toastStore.push(nextEnabled ? `Resumed ${mon.name}` : `Paused ${mon.name}`, { tone: 'info' });
			return;
		}
		this.state = {
			...this.state,
			monitors: this.state.monitors.map((m) =>
				m.id === mon.id
					? { ...m, enabled: nextEnabled, status: nextEnabled ? 'up' : 'paused' }
					: m
			)
		};
		this.persistMock();
	}

	async removeMonitor(mon: UptimeMonitor) {
		if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null) {
			this.busyId = mon.id;
			const res = await deleteLiveUptimeMonitor(
				panelStore.liveApiBase,
				mon.id,
				panelStore.liveNodeId()
			);
			this.busyId = null;
			if (!res.ok) {
				toastStore.push('Remove failed', { description: res.message, tone: 'danger' });
				return;
			}
			if (res.state) this.state = res.state;
			toastStore.push(`Removed ${mon.name}`, { tone: 'info' });
			return;
		}
		this.state = {
			...this.state,
			monitors: this.state.monitors.filter((m) => m.id !== mon.id)
		};
		this.persistMock();
		toastStore.push(`Removed ${mon.name}`, { tone: 'info' });
	}

	async checkOne(mon: UptimeMonitor) {
		if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null) {
			this.busyId = mon.id;
			const res = await checkLiveUptimeMonitor(
				panelStore.liveApiBase,
				mon.id,
				panelStore.liveNodeId()
			);
			this.busyId = null;
			if (!res.ok) {
				toastStore.push('Probe failed', { description: res.message, tone: 'danger' });
				return;
			}
			if (res.state) this.state = res.state;
			toastStore.push(`Probed ${mon.name}`, {
				description: res.monitor
					? `${res.monitor.status.toUpperCase()} · ${res.monitor.lastLatencyMs} ms`
					: undefined,
				tone: res.monitor?.status === 'down' ? 'danger' : 'ok'
			});
			return;
		}
		toastStore.push(`Probed ${mon.name}: UP (${mon.lastLatencyMs} ms)`, { tone: 'ok' });
	}

	async checkAll() {
		if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null) {
			this.checkingAll = true;
			const res = await checkAllLiveUptimeMonitors(
				panelStore.liveApiBase,
				panelStore.liveNodeId()
			);
			this.checkingAll = false;
			if (!res.ok) {
				toastStore.push('Check all failed', { description: res.message, tone: 'danger' });
				return;
			}
			if (res.state) this.state = res.state;
			toastStore.push('Probed all active monitors', { tone: 'ok' });
			return;
		}
		toastStore.push('All active monitors verified healthy', { tone: 'ok' });
	}

	async saveAlerts(payload: {
		enabled: boolean;
		channelType: 'telegram' | 'discord' | 'slack' | 'webhook';
		target?: string;
		notifyOnDown: boolean;
		notifyOnRecovery: boolean;
	}) {
		if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null) {
			const res = await updateLiveUptimeAlerts(
				panelStore.liveApiBase,
				payload,
				panelStore.liveNodeId()
			);
			if (!res.ok) {
				toastStore.push('Failed saving alert settings', {
					description: res.message,
					tone: 'danger'
				});
				return;
			}
			if (res.state) this.state = res.state;
			toastStore.push(res.message, { tone: 'ok' });
			return;
		}
		this.state = {
			...this.state,
			alertConfig: {
				...this.state.alertConfig,
				enabled: payload.enabled,
				channelType: payload.channelType,
				notifyOnDown: payload.notifyOnDown,
				notifyOnRecovery: payload.notifyOnRecovery,
				hasTarget: Boolean(payload.target?.trim() || this.state.alertConfig.hasTarget),
				targetPreview: payload.target?.trim()
					? 'configured (0600)'
					: this.state.alertConfig.targetPreview
			}
		};
		this.persistMock();
		toastStore.push('Uptime alert settings saved', { tone: 'ok' });
	}

	async sendTestAlert() {
		if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null) {
			const res = await testLiveUptimeAlerts(panelStore.liveApiBase, panelStore.liveNodeId());
			toastStore.push(res.ok ? 'Test alert delivered' : 'Test alert failed', {
				description: res.message,
				tone: res.ok ? 'ok' : 'danger'
			});
			return;
		}
		toastStore.push('Test alert simulated (mock mode)', { tone: 'ok' });
	}
}

export const uptimeStore = new UptimeStore();
