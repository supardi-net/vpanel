<script lang="ts">
	import {
		applyLiveSystemUpdate,
		checkLiveSystemUpdates,
		fetchLiveSystemUpdateStatus,
		rollbackLiveSystemUpdate,
		updateLiveSystemUpdateConfig,
		type SystemUpdateStatus
	} from '#lib/api/client';
	import Badge from '#lib/components/ui/Badge.svelte';
	import { confirmStore } from '#lib/stores/confirm.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { toastStore } from '#lib/stores/toast.svelte';
	import {
		AlertTriangle,
		ArrowUpCircle,
		CheckCircle2,
		Clock,
		Copy,
		ExternalLink,
		RefreshCw,
		RotateCcw,
		Server,
		ShieldCheck,
		Terminal
	} from '@lucide/svelte';

	const isLive = $derived(panelStore.backendMode === 'live' && panelStore.liveApiBase !== null);

	let status = $state<SystemUpdateStatus>({
		ok: true,
		currentVersion: '0.6.1',
		targetBinary: 'vpaneld',
		arch: 'amd64',
		binaryPath: '/usr/local/bin/vpaneld',
		systemdAvailable: true,
		repo: 'supardi-net/vpanel',
		channel: 'stable',
		autoCheckEnabled: true,
		lastCheckedAt: null,
		latestVersion: '0.6.1',
		updateAvailable: false,
		releaseNotes: 'Verified SHA-256 atomic self-update engine ready.',
		releaseUrl: 'https://github.com/supardi-net/vpanel/releases',
		publishedAt: null,
		downloadUrl: null,
		checksumUrl: null,
		backupAvailable: false,
		backupVersion: null,
		history: []
	});

	let loading = $state(false);
	let checking = $state(false);
	let applying = $state(false);
	let rollingBack = $state(false);
	let savingCfg = $state(false);
	let repoInput = $state('supardi-net/vpanel');
	let channelInput = $state<'stable' | 'prerelease'>('stable');
	let autoCheckInput = $state(true);
	let booted = false;

	const agentUpdateCmd = $derived(
		`curl -fsSL https://raw.githubusercontent.com/${status.repo}/main/scripts/install.sh | sudo sh -s -- --agent`
	);

	function syncInputs(s: SystemUpdateStatus) {
		status = s;
		repoInput = s.repo;
		channelInput = s.channel === 'prerelease' ? 'prerelease' : 'stable';
		autoCheckInput = s.autoCheckEnabled;
	}

	async function loadStatus() {
		if (!isLive || panelStore.liveApiBase === null) return;
		loading = true;
		const res = await fetchLiveSystemUpdateStatus(panelStore.liveApiBase);
		loading = false;
		if (res) {
			syncInputs(res);
		}
	}

	async function handleCheckUpdates() {
		checking = true;
		try {
			if (isLive && panelStore.liveApiBase !== null) {
				const res = await checkLiveSystemUpdates(panelStore.liveApiBase, channelInput);
				if (res.status) syncInputs(res.status);
				toastStore.push(res.ok ? 'Update check complete' : 'Update check failed', {
					description: res.message,
					tone: res.ok ? 'ok' : 'danger'
				});
				return;
			}
			const now = new Date().toISOString().replace('T', ' ').slice(0, 19) + ' UTC';
			status = {
				...status,
				lastCheckedAt: now,
				latestVersion: status.currentVersion,
				updateAvailable: false,
				history: [
					{
						id: `upd-${Date.now()}`,
						timestamp: now,
						action: 'check',
						fromVersion: status.currentVersion,
						toVersion: status.currentVersion,
						sha256Prefix: '-',
						status: 'ok',
						message: `Checked ${status.repo} (offline preview)`
					},
					...status.history
				].slice(0, 20)
			};
			toastStore.push(`vPanel v${status.currentVersion} is up to date`, { tone: 'ok' });
		} finally {
			checking = false;
		}
	}

	async function handleSaveConfig(e: SubmitEvent) {
		e.preventDefault();
		savingCfg = true;
		try {
			if (isLive && panelStore.liveApiBase !== null) {
				const res = await updateLiveSystemUpdateConfig(panelStore.liveApiBase, {
					channel: channelInput,
					autoCheckEnabled: autoCheckInput,
					repo: repoInput.trim()
				});
				if (!res) {
					toastStore.push('Failed saving update settings', {
						description: 'Verify repository uses owner/name format.',
						tone: 'danger'
					});
					return;
				}
				syncInputs(res);
				toastStore.push('Update channel settings saved', { tone: 'ok' });
				return;
			}
			status = {
				...status,
				channel: channelInput,
				autoCheckEnabled: autoCheckInput,
				repo: repoInput.trim() || status.repo
			};
			toastStore.push('Update settings saved (offline preview)', { tone: 'ok' });
		} finally {
			savingCfg = false;
		}
	}

	async function handleApplyUpdate(dryRun: boolean) {
		if (!dryRun) {
			const ok = await confirmStore.ask({
				title: `Apply Verified Update v${status.latestVersion}?`,
				description:
					'Downloads the release tarball, verifies its cryptographic SHA-256 against SHA256SUMS.txt, creates a backup binary, performs a POSIX atomic swap, and restarts vpaneld with a 15s auto-rollback health watchdog.',
				target: `v${status.currentVersion} -> v${status.latestVersion} (${status.binaryPath})`,
				consequence:
					'If the new binary fails /api/v1/health within 15 seconds, the previous binary backup is restored automatically.',
				confirmLabel: 'Hold to Apply Update',
				mode: 'hold'
			});
			if (!ok) return;
		}
		applying = true;
		try {
			if (isLive && panelStore.liveApiBase !== null) {
				const res = await applyLiveSystemUpdate(panelStore.liveApiBase, {
					targetVersion: status.latestVersion ?? undefined,
					downloadUrl: status.downloadUrl ?? undefined,
					checksumUrl: status.checksumUrl ?? undefined,
					dryRun
				});
				if (res.status) syncInputs(res.status);
				toastStore.push(
					res.ok
						? dryRun
							? 'Dry-run SHA-256 verification passed'
							: 'Update applied cleanly'
						: 'Update aborted',
					{
						description: res.message,
						tone: res.ok ? 'ok' : 'danger'
					}
				);
				return;
			}
			toastStore.push('Simulated update check (connect live daemon to swap binaries)', {
				tone: 'info'
			});
		} finally {
			applying = false;
		}
	}

	async function handleRollback() {
		const ok = await confirmStore.ask({
			title: `Rollback vpaneld to v${status.backupVersion ?? 'previous'}?`,
			description:
				'Atomically swaps the verified pre-update backup binary back into place and restarts vpaneld.service.',
			target: `${status.binaryPath} -> backup v${status.backupVersion ?? 'previous'}`,
			consequence: 'Active WebSocket terminal sessions will briefly reconnect during service restart.',
			confirmLabel: 'Hold to Rollback Binary',
			mode: 'hold'
		});
		if (!ok) return;
		rollingBack = true;
		try {
			if (isLive && panelStore.liveApiBase !== null) {
				const res = await rollbackLiveSystemUpdate(panelStore.liveApiBase);
				if (res.status) syncInputs(res.status);
				toastStore.push(res.ok ? 'Binary rolled back' : 'Rollback failed', {
					description: res.message,
					tone: res.ok ? 'warn' : 'danger'
				});
			}
		} finally {
			rollingBack = false;
		}
	}

	async function copyText(val: string, label: string) {
		try {
			await navigator.clipboard.writeText(val);
			toastStore.push(`${label} copied`, { tone: 'ok' });
		} catch {
			toastStore.push('Copy failed', { tone: 'warn' });
		}
	}

	$effect(() => {
		if (!booted && isLive) {
			booted = true;
			void loadStatus();
		}
	});
</script>

<div class="space-y-5">
	<!-- Hero Status Card -->
	<section class="vp-card p-5 space-y-4">
		<div class="flex flex-col justify-between gap-4 sm:flex-row sm:items-start">
			<div class="space-y-1">
				<div class="flex flex-wrap items-center gap-2">
					<ArrowUpCircle size={17} style="color: var(--accent);" />
					<h3 class="text-sm font-semibold">Panel Self-Update Engine</h3>
					<Badge tone={status.updateAvailable ? 'warn' : 'ok'} dot>
						{status.updateAvailable
							? `Update v${status.latestVersion} Ready`
							: `v${status.currentVersion} Up to Date`}
					</Badge>
				</div>
				<p class="text-xs" style="color: var(--text-secondary);">
					Verifies every GitHub Release tarball against <code class="font-mono">SHA256SUMS.txt</code>, performs a POSIX atomic swap, and runs a 15-second healthcheck auto-rollback watchdog.
				</p>
			</div>

			<button
				type="button"
				class="vp-btn vp-btn-primary shrink-0 self-start"
				disabled={checking || loading}
				onclick={() => void handleCheckUpdates()}
			>
				<RefreshCw size={13} class={checking ? 'animate-spin' : ''} />
				{checking ? 'Checking…' : 'Check for Updates'}
			</button>
		</div>

		<div class="grid grid-cols-2 gap-3 sm:grid-cols-4">
			<div class="vp-card-subtle p-3">
				<p class="text-[11px]" style="color: var(--text-muted);">Running Version</p>
				<p class="mt-0.5 font-mono text-sm font-semibold">v{status.currentVersion}</p>
				<p class="font-mono text-[10px]" style="color: var(--text-secondary);">
					{status.targetBinary} · linux/{status.arch}
				</p>
			</div>
			<div class="vp-card-subtle p-3">
				<p class="text-[11px]" style="color: var(--text-muted);">Latest Release</p>
				<p class="mt-0.5 font-mono text-sm font-semibold">
					{status.latestVersion ? `v${status.latestVersion}` : 'Not checked'}
				</p>
				<p class="text-[10px]" style="color: var(--text-secondary);">
					Channel: {status.channel}
				</p>
			</div>
			<div class="vp-card-subtle p-3">
				<p class="text-[11px]" style="color: var(--text-muted);">Service Supervisor</p>
				<p class="mt-0.5 font-mono text-sm font-semibold">
					{status.systemdAvailable ? 'systemd' : 'Container / Manual'}
				</p>
				<p class="truncate font-mono text-[10px]" style="color: var(--text-secondary);">
					{status.binaryPath}
				</p>
			</div>
			<div class="vp-card-subtle p-3">
				<p class="text-[11px]" style="color: var(--text-muted);">Last Checked</p>
				<p class="mt-0.5 font-mono text-xs font-semibold">
					{status.lastCheckedAt ?? 'Never'}
				</p>
				<p class="text-[10px]" style="color: var(--text-secondary);">
					{status.backupAvailable ? `Backup v${status.backupVersion} ready` : 'No rollback backup yet'}
				</p>
			</div>
		</div>

		{#if status.updateAvailable}
			<div
				class="rounded-xl border p-4 space-y-3"
				style="border-color: color-mix(in oklab, var(--accent) 45%, var(--border-subtle)); background: var(--accent-soft);"
			>
				<div class="flex flex-wrap items-center justify-between gap-2">
					<div class="flex items-center gap-2 text-xs font-semibold">
						<ShieldCheck size={15} style="color: var(--accent);" />
						<span>vPanel v{status.latestVersion} is ready to verify &amp; install</span>
					</div>
					{#if status.releaseUrl}
						<a
							href={status.releaseUrl}
							target="_blank"
							rel="noreferrer"
							class="inline-flex items-center gap-1 text-xs font-medium hover:underline"
							style="color: var(--accent);"
						>
							Release Notes
							<ExternalLink size={12} />
						</a>
					{/if}
				</div>
				{#if status.releaseNotes}
					<p class="whitespace-pre-line text-xs" style="color: var(--text-secondary);">
						{status.releaseNotes}
					</p>
				{/if}
				<div class="flex flex-wrap items-center gap-2">
					<button
						type="button"
						class="vp-btn vp-btn-secondary text-xs"
						disabled={applying || !status.downloadUrl}
						onclick={() => void handleApplyUpdate(true)}
					>
						<CheckCircle2 size={13} />
						Dry-Run Verify SHA-256
					</button>
					<button
						type="button"
						class="vp-btn vp-btn-primary text-xs"
						disabled={applying || !status.downloadUrl}
						onclick={() => void handleApplyUpdate(false)}
					>
						<ArrowUpCircle size={13} />
						{applying ? 'Applying Update…' : `Apply Verified Update v${status.latestVersion}`}
					</button>
				</div>
			</div>
		{:else if status.releaseNotes}
			<div
				class="flex items-start gap-2 rounded-xl border p-3 text-xs"
				style="border-color: var(--border-subtle); background: var(--bg-surface-subtle); color: var(--text-secondary);"
			>
				<CheckCircle2 size={14} class="mt-0.5 shrink-0" style="color: var(--ok);" />
				<span>{status.releaseNotes}</span>
			</div>
		{/if}
	</section>

	<!-- Atomic Rollback & Channel Config -->
	<div class="grid grid-cols-1 gap-4 lg:grid-cols-2">
		<section class="vp-card p-5 space-y-4">
			<div class="flex items-center gap-2">
				<RotateCcw size={15} style="color: var(--accent);" />
				<h4 class="text-sm font-semibold">Atomic Binary Rollback</h4>
			</div>
			<p class="text-xs leading-relaxed" style="color: var(--text-secondary);">
				Before every update, <code class="font-mono">vpaneld</code> preserves a verified copy of the running binary (<code class="font-mono">vpaneld.bak.&lt;ver&gt;</code>). If a new release fails <code class="font-mono">/api/v1/health</code> within 15s, rollback triggers automatically — or trigger it manually here.
			</p>
			<div class="flex items-center justify-between gap-2 pt-1">
				<Badge tone={status.backupAvailable ? 'ok' : 'neutral'}>
					{status.backupAvailable
						? `Backup v${status.backupVersion} on disk`
						: 'No previous backup stored'}
				</Badge>
				<button
					type="button"
					class="vp-btn vp-btn-secondary text-xs"
					disabled={!status.backupAvailable || rollingBack}
					onclick={() => void handleRollback()}
				>
					<RotateCcw size={13} />
					{rollingBack ? 'Rolling back…' : 'Rollback Binary'}
				</button>
			</div>
		</section>

		<section class="vp-card p-5 space-y-4">
			<div class="flex items-center gap-2">
				<Server size={15} style="color: var(--accent);" />
				<h4 class="text-sm font-semibold">Release Channel &amp; Source</h4>
			</div>
			<form class="space-y-3" onsubmit={handleSaveConfig}>
				<div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
					<label class="block space-y-1 text-xs font-medium">
						<span>GitHub Repository</span>
						<input
							type="text"
							required
							class="vp-input w-full font-mono text-xs"
							bind:value={repoInput}
						/>
					</label>
					<label class="block space-y-1 text-xs font-medium">
						<span>Update Channel</span>
						<select class="vp-input w-full text-xs" bind:value={channelInput}>
							<option value="stable">Stable Releases</option>
							<option value="prerelease">Pre-release / RC</option>
						</select>
					</label>
				</div>
				<label class="flex items-center gap-2 text-xs">
					<input type="checkbox" bind:checked={autoCheckInput} />
					<span>Enable periodic release checks (read-only; never auto-restarts without confirmation)</span>
				</label>
				<div class="flex justify-end">
					<button type="submit" class="vp-btn vp-btn-secondary text-xs" disabled={savingCfg}>
						{savingCfg ? 'Saving…' : 'Save Update Settings'}
					</button>
				</div>
			</form>
		</section>
	</div>

	<!-- Headless Agent Upgrade Snippet -->
	<section class="vp-card p-5 space-y-3">
		<div class="flex items-center gap-2">
			<Terminal size={15} style="color: var(--accent);" />
			<h4 class="text-sm font-semibold">Upgrading Remote Headless Agents (vpanel-agent)</h4>
		</div>
		<p class="text-xs" style="color: var(--text-secondary);">
			Re-running the official installer on target VPS nodes upgrades <code class="font-mono">/usr/local/bin/vpanel-agent</code> with SHA-256 verification while preserving existing <code class="font-mono">/etc/vpanel/vpanel-agent.env</code> and mTLS certificates.
		</p>
		<div
			class="flex items-center justify-between gap-2 rounded-lg border px-3 py-2 font-mono text-[11px]"
			style="background: var(--bg-terminal); color: #e4e4e7; border-color: #27272a; color-scheme: dark;"
		>
			<code class="truncate">{agentUpdateCmd}</code>
			<button
				type="button"
				class="shrink-0 rounded p-1 text-zinc-400 hover:text-zinc-100"
				aria-label="Copy agent update command"
				onclick={() => void copyText(agentUpdateCmd, 'Agent upgrade command')}
			>
				<Copy size={14} />
			</button>
		</div>
	</section>

	<!-- Update & Verification History -->
	<section class="vp-card p-5 space-y-3">
		<div class="flex items-center justify-between">
			<div class="flex items-center gap-2">
				<Clock size={15} style="color: var(--accent);" />
				<h4 class="text-sm font-semibold">Update &amp; Verification History</h4>
			</div>
			<Badge tone="neutral">{status.history.length} event(s)</Badge>
		</div>

		{#if status.history.length === 0}
			<div
				class="rounded-xl border p-8 text-center text-xs"
				style="border-color: var(--border-subtle); color: var(--text-muted);"
			>
				No update checks or swaps recorded yet. Click <strong>Check for Updates</strong> above to query GitHub Releases.
			</div>
		{:else}
			<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
			<div tabindex="0" role="region" aria-label="System update history" class="vp-table-wrapper">
				<table class="vp-table">
					<thead>
						<tr>
							<th scope="col">Timestamp</th>
							<th scope="col">Action</th>
							<th scope="col">Version</th>
							<th scope="col">SHA-256</th>
							<th scope="col">Status</th>
							<th scope="col">Details</th>
						</tr>
					</thead>
					<tbody>
						{#each status.history as item (item.id)}
							<tr>
								<th scope="row" class="whitespace-nowrap font-mono text-[11px]">{item.timestamp}</th>
								<td><Badge tone="neutral">{item.action}</Badge></td>
								<td class="whitespace-nowrap font-mono text-xs">
									v{item.fromVersion} → v{item.toVersion}
								</td>
								<td class="font-mono text-[11px]" style="color: var(--text-muted);">
									{item.sha256Prefix}
								</td>
								<td>
									<Badge
										tone={item.status === 'ok'
											? 'ok'
											: item.status === 'rolled-back'
												? 'warn'
												: 'danger'}
									>
										{item.status}
									</Badge>
								</td>
								<td class="text-xs" style="color: var(--text-secondary);">
									{#if item.status === 'failed'}
										<span class="inline-flex items-center gap-1" style="color: var(--danger);">
											<AlertTriangle size={12} class="shrink-0" />
											{item.message}
										</span>
									{:else}
										{item.message}
									{/if}
								</td>
							</tr>
						{/each}
					</tbody>
				</table>
			</div>
		{/if}
	</section>
</div>
