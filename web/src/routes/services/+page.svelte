<script lang="ts">
	import {
		fetchLiveProcesses,
		fetchLiveSystemLogs,
		signalLiveProcess,
		type LiveProcessEntry,
		type LiveSystemLogResponse
	} from '#lib/api/client';
	import type { SystemService } from '#lib/api/types';
	import Badge from '#lib/components/ui/Badge.svelte';
	import Modal from '#lib/components/ui/Modal.svelte';
	import Skeleton from '#lib/components/ui/Skeleton.svelte';
	import { t } from '#lib/i18n/index.svelte';
	import { confirmStore } from '#lib/stores/confirm.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { toastStore } from '#lib/stores/toast.svelte';
	import {
		Activity,
		ArrowUpCircle,
		CheckCircle2,
		Copy,
		FileText,
		OctagonX,
		Play,
		RefreshCw,
		RotateCw,
		ScrollText,
		Search,
		Shield,
		ShieldAlert,
		Square
	} from '@lucide/svelte';

	let activeSection = $state<'services' | 'logs' | 'processes' | 'os-updates'>('services');
	let search = $state('');
	let filter = $state<'all' | 'active' | 'inactive' | 'plugin'>('all');
	let viewingServiceName = $state<string | null>(null);
	let logQuery = $state('');

	// Live Server Log Viewer state
	let selectedLogSource = $state('nginx-error');
	let sysLogLines = $state(150);
	let sysLogQuery = $state('');
	let sysLogLoading = $state(false);
	let sysLogAutoRefresh = $state(false);
	let sysLogData = $state<LiveSystemLogResponse | null>(null);

	// Top Processes Manager state
	let procSort = $state<'cpu' | 'mem'>('cpu');
	let procQuery = $state('');
	let procLoading = $state(false);
	let procAutoRefresh = $state(false);
	let processes = $state<LiveProcessEntry[]>([]);

	const MOCK_LOG_SOURCES = [
		{ id: 'nginx-error', label: 'Nginx Error Log', path: '/var/log/nginx/error.log', available: true },
		{ id: 'nginx-access', label: 'Nginx Access Log', path: '/var/log/nginx/access.log', available: true },
		{ id: 'php-fpm', label: 'PHP-FPM Log', path: '/var/log/php8.2-fpm.log', available: true },
		{ id: 'mail', label: 'Mail Server (Postfix/Dovecot)', path: '/var/log/mail.log', available: true },
		{ id: 'mariadb', label: 'MariaDB / MySQL Log', path: '/var/log/mysql/error.log', available: true },
		{ id: 'postgres', label: 'PostgreSQL Log', path: '/var/log/postgresql/postgresql-16-main.log', available: false },
		{ id: 'fail2ban', label: 'Fail2Ban Intrusion Log', path: '/var/log/fail2ban.log', available: true },
		{ id: 'syslog', label: 'System / Auth Log', path: '/var/log/syslog', available: true }
	];

	async function loadSystemLogs() {
		if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null) {
			sysLogLoading = true;
			const res = await fetchLiveSystemLogs(
				panelStore.liveApiBase,
				selectedLogSource,
				sysLogLines,
				sysLogQuery,
				panelStore.liveNodeId()
			);
			sysLogLoading = false;
			if (res) sysLogData = res;
			return;
		}
		const sampleLines = [
			`2026-12-30 09:12:04 [notice] ${selectedLogSource}: service healthy and listening on configured socket`,
			`2026-12-30 09:14:22 [info] ${selectedLogSource}: TLS 1.3 handshake completed (ECDHE-ECDSA-AES256-GCM-SHA384)`,
			`2026-12-30 09:18:55 [info] ${selectedLogSource}: zero critical errors in recent window`
		].filter((l) => !sysLogQuery.trim() || l.toLowerCase().includes(sysLogQuery.trim().toLowerCase()));
		const meta = MOCK_LOG_SOURCES.find((s) => s.id === selectedLogSource) ?? MOCK_LOG_SOURCES[0];
		sysLogData = {
			ok: true,
			source: meta.id,
			path: meta.path,
			totalLines: sampleLines.length,
			lines: sampleLines,
			sources: MOCK_LOG_SOURCES
		};
	}

	async function loadProcesses() {
		if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null) {
			procLoading = true;
			const res = await fetchLiveProcesses(
				panelStore.liveApiBase,
				procSort,
				50,
				panelStore.liveNodeId()
			);
			procLoading = false;
			if (res) processes = res;
			return;
		}
		const sample: LiveProcessEntry[] = [
			{ pid: 1, name: 'systemd', cpuPct: 0.1, memoryMb: 12.4, status: 'Sleep', cmd: '/sbin/init', protected: true },
			{ pid: 412, name: 'vpaneld', cpuPct: 0.6, memoryMb: 28.5, status: 'Sleep', cmd: '/usr/local/bin/vpaneld', protected: true },
			{ pid: 688, name: 'nginx', cpuPct: 1.4, memoryMb: 42.1, status: 'Sleep', cmd: 'nginx: worker process', protected: false },
			{ pid: 904, name: 'php-fpm8.2', cpuPct: 3.8, memoryMb: 96.2, status: 'Run', cmd: 'php-fpm: pool www', protected: false },
			{ pid: 1120, name: 'mariadbd', cpuPct: 2.1, memoryMb: 184.0, status: 'Sleep', cmd: '/usr/sbin/mariadbd', protected: false }
		];
		processes = sample.sort((a, b) => (procSort === 'mem' ? b.memoryMb - a.memoryMb : b.cpuPct - a.cpuPct));
	}

	async function handleSignalProcess(proc: LiveProcessEntry, signal: 'TERM' | 'KILL') {
		const ok = await confirmStore.ask({
			title: signal === 'KILL' ? 'Force Kill Process (SIGKILL)?' : 'Terminate Process (SIGTERM)?',
			description:
				signal === 'KILL'
					? 'SIGKILL immediately terminates the process without cleanup or flushing open buffers.'
					: 'SIGTERM asks the process to shut down cleanly.',
			target: `${proc.name} (PID ${proc.pid})`,
			consequence: proc.cmd || proc.name,
			confirmLabel: signal === 'KILL' ? 'Hold to Send SIGKILL' : 'Hold to Send SIGTERM',
			tone: signal === 'KILL' ? 'danger' : 'warn',
			mode: 'hold'
		});
		if (!ok) return;

		if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null) {
			const res = await signalLiveProcess(
				panelStore.liveApiBase,
				proc.pid,
				signal,
				panelStore.liveNodeId()
			);
			if (!res.ok) {
				toastStore.push('Signal blocked', { description: res.message, tone: 'danger' });
				return;
			}
			toastStore.push(res.message, { tone: 'ok' });
			await loadProcesses();
			return;
		}
		processes = processes.filter((p) => p.pid !== proc.pid);
		toastStore.push(`Sent SIG${signal} to PID ${proc.pid} (${proc.name})`, { tone: 'ok' });
	}

	const filteredProcesses = $derived.by(() => {
		const q = procQuery.trim().toLowerCase();
		if (!q) return processes;
		return processes.filter(
			(p) =>
				p.name.toLowerCase().includes(q) ||
				p.cmd.toLowerCase().includes(q) ||
				String(p.pid).includes(q)
		);
	});

	$effect(() => {
		if (activeSection === 'logs' && sysLogAutoRefresh) {
			const id = setInterval(() => void loadSystemLogs(), 5000);
			return () => clearInterval(id);
		}
	});

	$effect(() => {
		if (activeSection === 'processes' && procAutoRefresh) {
			const id = setInterval(() => void loadProcesses(), 5000);
			return () => clearInterval(id);
		}
	});

	async function copySystemLogs() {
		if (!sysLogData) return;
		try {
			await navigator.clipboard.writeText(sysLogData.lines.join('\n'));
		} catch {
			// ignore headless
		}
		toastStore.push('Logs copied to clipboard', { tone: 'ok' });
	}

	const viewingService = $derived<SystemService | null>(
		viewingServiceName ? panelStore.services.find((s) => s.name === viewingServiceName) ?? null : null
	);

	const filteredServiceLogs = $derived.by(() => {
		if (!viewingService) return [];
		const q = logQuery.trim().toLowerCase();
		if (!q) return viewingService.logs;
		return viewingService.logs.filter((l) => l.toLowerCase().includes(q));
	});

	const filteredServices = $derived.by(() => {
		const q = search.trim().toLowerCase();
		return panelStore.services.filter((s) => {
			if (filter === 'active' && s.status !== 'active') return false;
			if (filter === 'inactive' && s.status === 'active') return false;
			if (filter === 'plugin' && !s.managedByPlugin) return false;
			if (q && !`${s.name} ${s.description}`.toLowerCase().includes(q)) return false;
			return true;
		});
	});
</script>

<div class="space-y-5">
	<!-- Section Switcher: Systemd Services vs OS Security Updates -->
	<div
		class="inline-flex rounded-xl border p-1 text-xs"
		style="background: var(--bg-surface-subtle); border-color: var(--border-subtle);"
		role="tablist"
		aria-label="Services and OS Updates"
	>
		<button
			type="button"
			role="tab"
			aria-selected={activeSection === 'services'}
			class="rounded-lg px-3 py-1.5 font-medium transition-colors"
			style={activeSection === 'services'
				? 'background: var(--bg-surface); color: var(--text-primary); box-shadow: var(--shadow-sm);'
				: 'color: var(--text-secondary);'}
			onclick={() => (activeSection = 'services')}
		>
			Systemd Units ({panelStore.services.length})
		</button>
		<button
			type="button"
			role="tab"
			aria-selected={activeSection === 'logs'}
			class="inline-flex items-center gap-1.5 rounded-lg px-3 py-1.5 font-medium transition-colors"
			style={activeSection === 'logs'
				? 'background: var(--bg-surface); color: var(--text-primary); box-shadow: var(--shadow-sm);'
				: 'color: var(--text-secondary);'}
			onclick={() => {
				activeSection = 'logs';
				void loadSystemLogs();
			}}
		>
			<ScrollText size={13} />
			Live Logs
		</button>
		<button
			type="button"
			role="tab"
			aria-selected={activeSection === 'processes'}
			class="inline-flex items-center gap-1.5 rounded-lg px-3 py-1.5 font-medium transition-colors"
			style={activeSection === 'processes'
				? 'background: var(--bg-surface); color: var(--text-primary); box-shadow: var(--shadow-sm);'
				: 'color: var(--text-secondary);'}
			onclick={() => {
				activeSection = 'processes';
				void loadProcesses();
			}}
		>
			<Activity size={13} />
			Top Processes
		</button>
		<button
			type="button"
			role="tab"
			aria-selected={activeSection === 'os-updates'}
			class="inline-flex items-center gap-1.5 rounded-lg px-3 py-1.5 font-medium transition-colors"
			style={activeSection === 'os-updates'
				? 'background: var(--bg-surface); color: var(--text-primary); box-shadow: var(--shadow-sm);'
				: 'color: var(--text-secondary);'}
			onclick={() => (activeSection = 'os-updates')}
		>
			<span>OS Security Updates (apt/dnf)</span>
			{#if panelStore.pendingSecurityOsUpdatesCount > 0}
				<Badge tone="warn">{panelStore.pendingSecurityOsUpdatesCount} CVE</Badge>
			{/if}
		</button>
	</div>

	{#if activeSection === 'services'}
	<div class="flex flex-col justify-between gap-3 sm:flex-row sm:items-center">
		<div>
			<h2 class="text-lg font-semibold tracking-tight">{t('services.title')}</h2>
			<p class="mt-0.5 text-xs" style="color: var(--text-secondary);">
				{t('services.subtitle')}
			</p>
		</div>

		<div class="flex flex-wrap items-center gap-2">
			<div class="relative">
				<Search
					size={14}
					class="pointer-events-none absolute top-1/2 left-3 -translate-y-1/2"
					style="color: var(--text-muted);"
				/>
				<input
					type="search"
					bind:value={search}
					placeholder={t('services.searchPlaceholder')}
					aria-label={t('services.searchAria')}
					class="vp-input pl-9"
				/>
			</div>

			<div
				class="inline-flex rounded-lg border p-0.5 text-xs"
				style="background: var(--bg-surface-subtle); border-color: var(--border-subtle);"
			>
				{#each [
					{ id: 'all', label: t('common.all') },
					{ id: 'active', label: t('common.active') },
					{ id: 'inactive', label: t('common.inactive') },
					{ id: 'plugin', label: t('services.tabPlugin') }
				] as tab (tab.id)}
					<button
						type="button"
						onclick={() => (filter = tab.id as typeof filter)}
						class="rounded-md px-2.5 py-1.5 font-medium"
						style={filter === tab.id
							? 'background: var(--bg-surface); color: var(--text-primary); box-shadow: var(--shadow-sm);'
							: 'color: var(--text-secondary);'}
					>
						{tab.label}
					</button>
				{/each}
			</div>
		</div>
	</div>

	<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
	<div tabindex="0" role="region" aria-label={t('services.title')} class="vp-table-wrapper">
		<table class="vp-table">
			<thead>
				<tr>
					<th>{t('services.colUnit')}</th>
					<th>{t('common.status')}</th>
					<th>{t('services.colBoot')}</th>
					<th>{t('services.colResource')}</th>
					<th>{t('services.colUptime')}</th>
					<th class="text-right">{t('common.actions')}</th>
				</tr>
			</thead>
			<tbody>
				{#if panelStore.isSectionLoading('services')}
					{#each [1, 2, 3, 4, 5] as row (row)}
						<tr aria-busy="true">
							<td colspan="6" class="py-3">
								<div class="flex items-center justify-between gap-4">
									<div class="space-y-1.5 flex-1">
										<Skeleton class="h-4 w-40" />
										<Skeleton class="h-3 w-64" />
									</div>
									<Skeleton class="h-5 w-16 rounded-full" />
									<Skeleton class="h-4 w-24" />
								</div>
							</td>
						</tr>
					{/each}
				{:else}
				{#each filteredServices as svc (svc.name)}
					<tr>
						<th scope="row">
							<div class="flex flex-col gap-0.5">
								<div class="flex items-center gap-2">
									<span class="font-mono text-xs font-semibold">{svc.name}</span>
									{#if svc.managedByPlugin}
										<Badge tone="accent">{t('services.tabPlugin')}</Badge>
									{/if}
								</div>
								<span class="text-xs font-normal" style="color: var(--text-secondary);">
									{svc.description}
								</span>
							</div>
						</th>
						<td>
							{#if svc.status === 'active'}
								<Badge tone="ok" dot>active</Badge>
							{:else if svc.status === 'failed'}
								<Badge tone="danger" dot>failed</Badge>
							{:else}
								<Badge tone="neutral" dot>inactive</Badge>
							{/if}
						</td>
						<td>
							<button
								type="button"
								class="rounded-md border px-2 py-0.5 font-mono text-xs"
								style={svc.enabledAtBoot
									? 'background: var(--ok-soft); color: var(--ok); border-color: transparent;'
									: 'background: var(--bg-surface-subtle); color: var(--text-muted); border-color: var(--border-subtle);'}
								onclick={() => panelStore.controlService(svc.name, 'toggleBoot')}
							>
								{svc.enabledAtBoot ? 'enabled' : 'disabled'}
							</button>
						</td>
						<td class="font-mono text-xs" style="color: var(--text-secondary);">
							{svc.memoryMb} MB · {svc.cpuPercent}%
							{#if svc.pid}
								<span style="color: var(--text-muted);">(PID {svc.pid})</span>
							{/if}
						</td>
						<td class="font-mono text-xs" style="color: var(--text-secondary);">{svc.uptime}</td>
						<td>
							<div class="flex items-center justify-end gap-1">
								{#if svc.status === 'active'}
									<button
										type="button"
										class="vp-btn vp-btn-ghost p-1.5"
										title="Restart"
										aria-label="Restart {svc.name}"
										onclick={() => panelStore.controlService(svc.name, 'restart')}
									>
										<RotateCw size={14} />
									</button>
									<button
										type="button"
										class="vp-btn vp-btn-ghost p-1.5"
										title="Stop"
										aria-label="Stop {svc.name}"
										disabled={svc.name === 'vpaneld.service'}
										onclick={async () => {
											const ok = await confirmStore.ask({
												title: 'Stop Systemd Service?',
												description:
													'Stopping a running daemon immediately interrupts active connections and workloads served by this unit.',
												target: svc.name,
												consequence:
													'Any websites, databases, or background jobs depending on this service will go offline until started again.',
												confirmLabel: 'Hold to Stop Service',
												tone: 'warn',
												mode: 'hold'
											});
											if (ok) panelStore.controlService(svc.name, 'stop');
										}}
									>
										<Square size={14} />
									</button>
								{:else}
									<button
										type="button"
										class="vp-btn vp-btn-secondary px-2.5 py-1 text-xs"
										onclick={() => panelStore.controlService(svc.name, 'start')}
									>
										<Play size={13} />
										{t('services.start')}
									</button>
								{/if}
								<button
									type="button"
									class="vp-btn vp-btn-ghost p-1.5"
									title="View journalctl logs"
									aria-label="Logs {svc.name}"
									onclick={() => {
										viewingServiceName = svc.name;
										void panelStore.loadLiveServiceLogs(svc.name);
									}}
								>
									<FileText size={14} />
								</button>
							</div>
						</td>
					</tr>
				{/each}
				{/if}
			</tbody>
		</table>
	</div>
	{:else if activeSection === 'logs'}
	<!-- Live Server Log Viewer -->
	<section class="space-y-4">
		<div class="vp-card flex flex-col justify-between gap-3 p-4 lg:flex-row lg:items-center">
			<div class="flex flex-wrap items-center gap-2">
				<select
					aria-label="Log source"
					class="vp-input text-xs font-medium"
					bind:value={selectedLogSource}
					onchange={() => void loadSystemLogs()}
				>
					{#each sysLogData?.sources ?? MOCK_LOG_SOURCES as src (src.id)}
						<option value={src.id}>
							{src.label}{src.available ? '' : ' (journalctl fallback)'}
						</option>
					{/each}
				</select>
				<select
					aria-label="Tail lines"
					class="vp-input text-xs font-mono"
					bind:value={sysLogLines}
					onchange={() => void loadSystemLogs()}
				>
					<option value={50}>Last 50 lines</option>
					<option value={150}>Last 150 lines</option>
					<option value={300}>Last 300 lines</option>
				</select>
				<form
					class="relative"
					onsubmit={(e) => {
						e.preventDefault();
						void loadSystemLogs();
					}}
				>
					<Search
						size={13}
						class="pointer-events-none absolute top-1/2 left-2.5 -translate-y-1/2"
						style="color: var(--text-muted);"
					/>
					<input
						type="search"
						placeholder="Filter grep..."
						aria-label="Filter log lines"
						class="vp-input pl-8 text-xs font-mono"
						bind:value={sysLogQuery}
					/>
				</form>
			</div>
			<div class="flex flex-wrap items-center gap-2">
				<label class="inline-flex items-center gap-1.5 text-xs" style="color: var(--text-secondary);">
					<input type="checkbox" bind:checked={sysLogAutoRefresh} class="size-3.5 accent-indigo-500" />
					Auto (5s)
				</label>
				<button type="button" class="vp-btn vp-btn-secondary text-xs" onclick={() => void copySystemLogs()}>
					<Copy size={13} />
					Copy
				</button>
				<button
					type="button"
					class="vp-btn vp-btn-primary text-xs"
					disabled={sysLogLoading}
					onclick={() => void loadSystemLogs()}
				>
					<RefreshCw size={13} class={sysLogLoading ? 'animate-spin' : ''} />
					{sysLogLoading ? 'Loading…' : 'Refresh'}
				</button>
			</div>
		</div>

		<div class="vp-card overflow-hidden">
			<div
				class="flex items-center justify-between border-b px-4 py-2 font-mono text-[11px]"
				style="border-color: var(--border-subtle); color: var(--text-muted);"
			>
				<span>{sysLogData?.path ?? selectedLogSource}</span>
				<span>{sysLogData ? `${sysLogData.lines.length} / ${sysLogData.totalLines} lines` : ''}</span>
			</div>
			<div
				class="max-h-[520px] overflow-auto p-4 font-mono text-xs leading-relaxed"
				style="background: var(--bg-terminal); color: #e4e4e7; color-scheme: dark;"
			>
				{#if sysLogLoading && !sysLogData}
					<div class="text-slate-400">Loading server logs…</div>
				{:else if !sysLogData || sysLogData.lines.length === 0}
					<div class="text-slate-400">No log entries found for this source / filter.</div>
				{:else}
					{#each sysLogData.lines as line, idx (idx)}
						<div class="whitespace-pre-wrap break-all py-0.5 hover:bg-white/5">{line}</div>
					{/each}
				{/if}
			</div>
		</div>
	</section>
	{:else if activeSection === 'processes'}
	<!-- Top Processes Manager -->
	<section class="space-y-4">
		<div class="vp-card flex flex-col justify-between gap-3 p-4 sm:flex-row sm:items-center">
			<div class="flex flex-wrap items-center gap-2">
				<div class="relative">
					<Search
						size={13}
						class="pointer-events-none absolute top-1/2 left-2.5 -translate-y-1/2"
						style="color: var(--text-muted);"
					/>
					<input
						type="search"
						placeholder="Filter PID or process..."
						aria-label="Filter processes"
						class="vp-input pl-8 text-xs font-mono"
						bind:value={procQuery}
					/>
				</div>
				<div
					class="inline-flex rounded-lg border p-0.5 text-xs"
					style="background: var(--bg-surface-subtle); border-color: var(--border-subtle);"
				>
					<button
						type="button"
						class="rounded-md px-2.5 py-1 font-medium"
						style={procSort === 'cpu'
							? 'background: var(--bg-surface); color: var(--text-primary); box-shadow: var(--shadow-sm);'
							: 'color: var(--text-secondary);'}
						onclick={() => {
							procSort = 'cpu';
							void loadProcesses();
						}}
					>
						Sort CPU %
					</button>
					<button
						type="button"
						class="rounded-md px-2.5 py-1 font-medium"
						style={procSort === 'mem'
							? 'background: var(--bg-surface); color: var(--text-primary); box-shadow: var(--shadow-sm);'
							: 'color: var(--text-secondary);'}
						onclick={() => {
							procSort = 'mem';
							void loadProcesses();
						}}
					>
						Sort Memory
					</button>
				</div>
			</div>
			<div class="flex items-center gap-2">
				<label class="inline-flex items-center gap-1.5 text-xs" style="color: var(--text-secondary);">
					<input type="checkbox" bind:checked={procAutoRefresh} class="size-3.5 accent-indigo-500" />
					Auto (5s)
				</label>
				<button
					type="button"
					class="vp-btn vp-btn-primary text-xs"
					disabled={procLoading}
					onclick={() => void loadProcesses()}
				>
					<RefreshCw size={13} class={procLoading ? 'animate-spin' : ''} />
					{procLoading ? 'Scanning…' : 'Refresh'}
				</button>
			</div>
		</div>

		<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
		<div tabindex="0" role="region" aria-label="Running processes" class="vp-table-wrapper">
			<table class="vp-table">
				<thead>
					<tr>
						<th>PID</th>
						<th>Process &amp; Command</th>
						<th>CPU %</th>
						<th>Memory</th>
						<th>Status</th>
						<th class="text-right">Signal</th>
					</tr>
				</thead>
				<tbody>
					{#if procLoading && processes.length === 0}
						{#each [1, 2, 3, 4] as row (row)}
							<tr aria-busy="true">
								<td colspan="6" class="py-3"><Skeleton class="h-4 w-full" /></td>
							</tr>
						{/each}
					{:else if filteredProcesses.length === 0}
						<tr>
							<td colspan="6" class="py-10 text-center text-xs" style="color: var(--text-muted);">
								No matching processes found.
							</td>
						</tr>
					{:else}
						{#each filteredProcesses as proc (proc.pid)}
							<tr>
								<th scope="row" class="font-mono text-xs">{proc.pid}</th>
								<td>
									<div class="font-mono text-xs font-semibold">{proc.name}</div>
									{#if proc.cmd}
										<div class="max-w-md truncate font-mono text-[11px]" style="color: var(--text-muted);">
											{proc.cmd}
										</div>
									{/if}
								</td>
								<td class="font-mono text-xs" style={proc.cpuPct >= 50 ? 'color: var(--danger); font-weight: 600;' : ''}>
									{proc.cpuPct.toFixed(1)}%
								</td>
								<td class="font-mono text-xs" style="color: var(--text-secondary);">
									{proc.memoryMb.toFixed(1)} MB
								</td>
								<td>
									<Badge tone={proc.status === 'Run' ? 'ok' : 'neutral'}>{proc.status}</Badge>
								</td>
								<td>
									<div class="flex items-center justify-end gap-1">
										{#if proc.protected}
											<Badge tone="info">
												<Shield size={11} />
												Protected
											</Badge>
										{:else}
											<button
												type="button"
												class="vp-btn vp-btn-ghost px-2 py-1 text-xs"
												style="color: var(--warn);"
												onclick={() => void handleSignalProcess(proc, 'TERM')}
											>
												TERM
											</button>
											<button
												type="button"
												class="vp-btn vp-btn-ghost px-2 py-1 text-xs"
												style="color: var(--danger);"
												onclick={() => void handleSignalProcess(proc, 'KILL')}
											>
												<OctagonX size={12} />
												KILL
											</button>
										{/if}
									</div>
								</td>
							</tr>
						{/each}
					{/if}
				</tbody>
			</table>
		</div>
	</section>
	{:else}
	<!-- OS Security Updates Panel (Strictly Isolated from .vpkg Plugins) -->
	<section class="space-y-4">
		<div class="vp-card p-5 flex flex-col justify-between gap-4 sm:flex-row sm:items-center">
			<div>
				<div class="flex items-center gap-2">
					<ShieldAlert size={16} style="color: var(--warn);" />
					<h2 class="text-base font-semibold tracking-tight">OS Package &amp; Security CVE Updates</h2>
				</div>
				<p class="mt-1 text-xs" style="color: var(--text-secondary);">
					Managed via native distro repository (<code class="font-mono">apt</code>/<code class="font-mono">dnf</code>) and strictly isolated from vPanel <code class="font-mono">.vpkg</code> plugin updates.
				</p>
			</div>
			<div class="flex flex-wrap items-center gap-2 shrink-0">
				<button
					type="button"
					class="vp-btn vp-btn-primary text-xs"
					disabled={panelStore.pendingSecurityOsUpdatesCount === 0}
					onclick={() => panelStore.applyOsSecurityUpdates(true)}
				>
					<ArrowUpCircle size={14} />
					Apply Security CVEs Only ({panelStore.pendingSecurityOsUpdatesCount})
				</button>
				<button
					type="button"
					class="vp-btn vp-btn-secondary text-xs"
					disabled={panelStore.osUpdates.length === 0}
					onclick={() => panelStore.applyOsSecurityUpdates(false)}
				>
					Upgrade All ({panelStore.osUpdates.length})
				</button>
			</div>
		</div>

		{#if panelStore.isSectionLoading('osUpdates')}
			<div class="vp-card space-y-3 p-5" aria-busy="true">
				{#each [1, 2, 3] as row (row)}
					<div class="flex items-center justify-between gap-4">
						<Skeleton class="h-4 w-48" />
						<Skeleton class="h-5 w-24 rounded-full" />
						<Skeleton class="h-4 w-32" />
					</div>
				{/each}
			</div>
		{:else if panelStore.osUpdates.length === 0}
			<div class="vp-card flex flex-col items-center justify-center p-10 text-center">
				<CheckCircle2 size={28} style="color: var(--ok);" />
				<p class="mt-3 text-sm font-semibold">Operating System is fully patched!</p>
				<p class="mt-1 text-xs" style="color: var(--text-secondary);">
					Zero pending CVE or package advisories for {panelStore.system.os}.
				</p>
			</div>
		{:else}
			<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
			<div tabindex="0" role="region" aria-label="Pending OS package updates" class="vp-table-wrapper">
				<table class="vp-table">
					<thead>
						<tr>
							<th>Package</th>
							<th>Advisory</th>
							<th>Installed → Candidate</th>
							<th>Download</th>
						</tr>
					</thead>
					<tbody>
						{#each panelStore.osUpdates as upd (upd.id)}
							<tr>
								<th scope="row" class="font-mono text-xs font-semibold">{upd.pkg}</th>
								<td>
									{#if upd.isSecurityCve}
										<Badge tone="danger" dot>{upd.cveId ?? 'Security CVE'}</Badge>
									{:else}
										<Badge tone="neutral">Bugfix / Minor</Badge>
									{/if}
								</td>
								<td class="font-mono text-xs">
									<span style="color: var(--text-muted);">{upd.currentVersion}</span>
									<span> → </span>
									<span style="color: var(--ok);">{upd.candidateVersion}</span>
								</td>
								<td class="font-mono text-xs" style="color: var(--text-secondary);">
									{upd.sizeKb} KB
								</td>
							</tr>
						{/each}
					</tbody>
				</table>
			</div>
		{/if}
	</section>
	{/if}
</div>

<Modal
	open={viewingService !== null}
	title={viewingService ? t('services.logsTitle', { name: viewingService.name }) : ''}
	subtitle={viewingService?.description}
	size="lg"
	onclose={() => {
		viewingServiceName = null;
		logQuery = '';
	}}
>
	{#if viewingService}
		<div class="space-y-3">
			<div class="relative">
				<Search
					size={13}
					class="pointer-events-none absolute top-1/2 left-3 -translate-y-1/2"
					style="color: var(--text-muted);"
				/>
				<input
					type="search"
					aria-label="Filter journalctl logs"
					placeholder="Filter log lines (e.g. error, warn, started)..."
					class="vp-input w-full pl-9 text-xs font-mono"
					bind:value={logQuery}
				/>
			</div>
			<div
				class="rounded-lg border p-4 font-mono text-xs leading-relaxed"
				style="background: var(--bg-terminal); color: #e4e4e7; border-color: #27272a; color-scheme: dark;"
			>
				{#if filteredServiceLogs.length === 0}
					<div class="text-slate-400">No log lines match your filter.</div>
				{:else}
					{#each filteredServiceLogs as line, idx (idx)}
						<div class="py-0.5">{line}</div>
					{/each}
				{/if}
			</div>
		</div>
	{/if}

	{#snippet footer()}
		<button type="button" class="vp-btn vp-btn-primary" onclick={() => (viewingServiceName = null)}>
			{t('common.close')}
		</button>
	{/snippet}
</Modal>
