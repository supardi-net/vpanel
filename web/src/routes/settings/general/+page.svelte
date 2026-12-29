<script lang="ts">
	import {
		applyLiveCoreUpdate,
		checkLiveCoreUpdate,
		rollbackLiveCoreUpdate,
		type CoreUpdateStatus
	} from '#lib/api/client';
	import Badge from '#lib/components/ui/Badge.svelte';
	import { t } from '#lib/i18n/index.svelte';
	import { confirmStore } from '#lib/stores/confirm.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { toastStore } from '#lib/stores/toast.svelte';
	import {
		ArrowUpCircle,
		CheckCircle2,
		ExternalLink,
		RefreshCw,
		RotateCcw,
		Save,
		ShieldCheck
	} from '@lucide/svelte';

	let hostname = $state(panelStore.settings.hostname);
	let timezone = $state(panelStore.settings.timezone);
	let panelPort = $state(panelStore.settings.panelPort);
	let customerPortalPort = $state(panelStore.settings.customerPortalPort);

	let checkingUpdate = $state(false);
	let applyingUpdate = $state(false);
	let updateStatus = $state<CoreUpdateStatus | null>(null);
	let lastVerifySha = $state<string | null>(null);

	$effect(() => {
		hostname = panelStore.settings.hostname;
		timezone = panelStore.settings.timezone;
		panelPort = panelStore.settings.panelPort;
		customerPortalPort = panelStore.settings.customerPortalPort;
	});

	function formatBytesMb(bytes?: number | null): string {
		if (!bytes) return '—';
		return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
	}

	async function handleCheckUpdates() {
		checkingUpdate = true;
		lastVerifySha = null;
		try {
			if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null) {
				const res = await checkLiveCoreUpdate(panelStore.liveApiBase, panelStore.liveNodeId());
				if (res) {
					updateStatus = res;
					if (res.error) {
						toastStore.push('Release server unreachable', {
							description: res.error,
							tone: 'warn'
						});
					} else if (res.updateAvailable) {
						toastStore.push(`vPanel v${res.latestVersion} is available!`, {
							description: `Current: v${res.currentVersion} (${res.arch})`,
							tone: 'info'
						});
					} else {
						toastStore.push(`vPanel v${res.currentVersion} is up to date`, { tone: 'ok' });
					}
					return;
				}
			}
			// Mock / Phase 1 preview fallback
			const cur = panelStore.activeServer.agentVersion || '0.4.0';
			updateStatus = {
				currentVersion: cur,
				latestVersion: cur,
				latestTag: `v${cur}`,
				updateAvailable: false,
				channel: 'stable',
				role: panelStore.activeServer.connectionMode === 'local' ? 'control-plane' : 'agent',
				arch: 'amd64',
				runtime: 'systemd',
				canSelfUpdate: true,
				assetName:
					panelStore.activeServer.connectionMode === 'local'
						? 'vpaneld-linux-amd64.tar.gz'
						: 'vpanel-agent-linux-amd64.tar.gz',
				assetSizeBytes: 5301440,
				releaseUrl: `https://github.com/supardi-net/vpanel/releases/tag/v${cur}`,
				releaseNotes:
					'Rust Micro-Core + 4 Official Sidecar Plugins (Nginx, Docker, PostgreSQL, Restic Backup) + AES-256-GCM SQLite Hardening + Persistent Sessions.',
				checkedAt: 'Just now',
				hasRollbackBinary: false,
				error: null
			};
			toastStore.push(`vPanel v${cur} is up to date (Mock Mode)`, { tone: 'ok' });
		} finally {
			checkingUpdate = false;
		}
	}

	async function handleApplyUpdate(dryRun: boolean) {
		if (!updateStatus) return;
		if (!dryRun) {
			const ok = await confirmStore.ask({
				title: `Update vPanel Core to v${updateStatus.latestVersion}?`,
				description:
					'Downloads the official release archive, verifies its SHA-256 checksum against SHA256SUMS.txt, backs up the current binary (.prev), atomically swaps binaries, and restarts the systemd service.',
				target: `${panelStore.activeServer.name} · v${updateStatus.currentVersion} → v${updateStatus.latestVersion} (${updateStatus.assetName})`,
				consequence:
					'The daemon will restart briefly (~2 seconds). Your SQLite database, installed plugins, and persistent login session remain intact.',
				confirmLabel: 'Hold to Update vPanel',
				tone: 'warn',
				mode: 'hold'
			});
			if (!ok) return;
		}

		applyingUpdate = true;
		try {
			if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null) {
				const res = await applyLiveCoreUpdate(
					panelStore.liveApiBase,
					{ targetTag: updateStatus.latestTag, dryRun },
					panelStore.liveNodeId()
				);
				if (res.ok) {
					if (res.sha256) lastVerifySha = res.sha256;
					toastStore.push(
						dryRun
							? `SHA-256 Release Package Verified`
							: `vPanel updated to v${res.targetVersion ?? updateStatus.latestVersion}`,
						{
							description: res.message,
							tone: 'ok'
						}
					);
				} else {
					toastStore.push(dryRun ? 'Verification failed' : 'Self-update aborted', {
						description: res.message,
						tone: 'danger'
					});
				}
				return;
			}

			toastStore.push(
				dryRun ? 'Release checksum verified (Mock)' : 'Core update simulated (Mock)',
				{ tone: 'ok' }
			);
		} finally {
			applyingUpdate = false;
		}
	}

	async function handleRollbackCore() {
		const ok = await confirmStore.ask({
			title: 'Rollback vPanel Core Binary?',
			description:
				'Restores the previous saved binary (.prev) atomically and restarts the systemd service.',
			target: panelStore.activeServer.name,
			consequence: 'The panel daemon will restart immediately on the previous release.',
			confirmLabel: 'Hold to Rollback Core',
			tone: 'danger',
			mode: 'hold'
		});
		if (!ok) return;

		if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null) {
			const res = await rollbackLiveCoreUpdate(panelStore.liveApiBase, panelStore.liveNodeId());
			toastStore.push(res.ok ? 'Core rollback triggered' : 'Rollback failed', {
				description: res.message,
				tone: res.ok ? 'warn' : 'danger'
			});
		}
	}

	function handleSave(e: SubmitEvent) {
		e.preventDefault();
		panelStore.updateSettings({
			hostname: hostname.trim() || panelStore.settings.hostname,
			timezone,
			panelPort: Number(panelPort) || 8443,
			customerPortalPort: Number(customerPortalPort) || 2083
		});
	}
</script>

<div class="space-y-5">
	<!-- vPanel Core Version & Self-Update Card -->
	<section class="vp-card space-y-4 p-5">
		<div class="flex flex-col justify-between gap-3 sm:flex-row sm:items-center">
			<div>
				<div class="flex flex-wrap items-center gap-2">
					<h3 class="text-sm font-semibold">vPanel Core Updates</h3>
					<Badge tone="neutral">v{updateStatus?.currentVersion ?? panelStore.activeServer.agentVersion}</Badge>
					{#if updateStatus}
						{#if updateStatus.updateAvailable}
							<Badge tone="warn" dot>Update v{updateStatus.latestVersion} available</Badge>
						{:else if !updateStatus.error}
							<Badge tone="ok" dot>Up to date</Badge>
						{/if}
						<Badge tone="info">{updateStatus.runtime} · linux/{updateStatus.arch}</Badge>
					{/if}
				</div>
				<p class="mt-1 text-xs" style="color: var(--text-secondary);">
					Checks GitHub Releases, verifies <code class="font-mono">SHA256SUMS.txt</code>, keeps a
					<code class="font-mono">.prev</code> rollback binary, and restarts safely without dropping your login session.
				</p>
			</div>

			<button
				type="button"
				class="vp-btn vp-btn-secondary shrink-0 self-start sm:self-auto"
				disabled={checkingUpdate}
				onclick={() => void handleCheckUpdates()}
			>
				<RefreshCw size={14} class={checkingUpdate ? 'animate-spin' : ''} />
				{checkingUpdate ? 'Checking...' : 'Check for Updates'}
			</button>
		</div>

		{#if updateStatus}
			<div
				class="vp-card-subtle space-y-3 p-3.5 text-xs"
				style="color: var(--text-secondary);"
			>
				<div class="flex flex-wrap items-center justify-between gap-2">
					<div class="flex flex-wrap items-center gap-x-4 gap-y-1 font-mono text-[11px]">
						<span>Latest: <strong style="color: var(--text-primary);">{updateStatus.latestTag}</strong></span>
						<span>Package: {updateStatus.assetName} ({formatBytesMb(updateStatus.assetSizeBytes)})</span>
						<span>Checked: {updateStatus.checkedAt}</span>
					</div>
					<a
						href={updateStatus.releaseUrl}
						target="_blank"
						rel="noreferrer"
						class="inline-flex items-center gap-1 text-[11px] font-medium hover:underline"
						style="color: var(--accent);"
					>
						Release Notes
						<ExternalLink size={11} />
					</a>
				</div>

				{#if updateStatus.error}
					<p class="rounded-lg px-2.5 py-1.5 text-[11px]" style="background: var(--warn-soft); color: var(--warn);">
						{updateStatus.error}
					</p>
				{/if}

				{#if updateStatus.runtime === 'docker'}
					<p class="rounded-lg px-2.5 py-1.5 text-[11px]" style="background: var(--info-soft); color: var(--info);">
						Running inside Docker container — in-place binary replacement is locked for safety. Use
						<code class="font-mono">Verify SHA-256 (Dry-Run)</code> here or rebuild the container image to upgrade.
					</p>
				{/if}

				{#if lastVerifySha}
					<div
						class="flex items-center gap-2 rounded-lg px-2.5 py-1.5 font-mono text-[11px]"
						style="background: var(--ok-soft); color: var(--ok);"
					>
						<CheckCircle2 size={13} class="shrink-0" />
						<span class="truncate">SHA-256 Verified: {lastVerifySha}</span>
					</div>
				{/if}

				<div class="flex flex-wrap items-center justify-end gap-2 pt-1">
					{#if updateStatus.hasRollbackBinary && updateStatus.canSelfUpdate}
						<button
							type="button"
							class="vp-btn vp-btn-danger text-xs"
							disabled={applyingUpdate}
							onclick={() => void handleRollbackCore()}
						>
							<RotateCcw size={13} />
							Rollback Previous Binary
						</button>
					{/if}

					<button
						type="button"
						class="vp-btn vp-btn-secondary text-xs"
						disabled={applyingUpdate || !updateStatus.assetUrl}
						onclick={() => void handleApplyUpdate(true)}
					>
						<ShieldCheck size={13} />
						{applyingUpdate ? 'Verifying...' : 'Verify SHA-256 (Dry-Run)'}
					</button>

					{#if updateStatus.updateAvailable && updateStatus.canSelfUpdate}
						<button
							type="button"
							class="vp-btn vp-btn-primary text-xs"
							disabled={applyingUpdate}
							onclick={() => void handleApplyUpdate(false)}
						>
							<ArrowUpCircle size={14} />
							Update to v{updateStatus.latestVersion}
						</button>
					{/if}
				</div>
			</div>
		{/if}
	</section>

	<!-- General Node Configuration -->
	<form onsubmit={handleSave} class="vp-card space-y-5 p-5">
		<div>
			<h3 class="text-sm font-semibold">{t('settings.tabGeneral')}</h3>
			<p class="mt-1 text-xs" style="color: var(--text-secondary);">
				Node: <span class="font-mono font-medium">{panelStore.activeServer.name}</span> ({panelStore
					.system.ipv4})
			</p>
		</div>

		<div class="grid grid-cols-1 gap-4 sm:grid-cols-2">
			<label class="block space-y-1.5 text-xs font-medium">
				<span>{t('settings.hostname')}</span>
				<input type="text" bind:value={hostname} class="vp-input w-full font-mono" />
			</label>
			<label class="block space-y-1.5 text-xs font-medium">
				<span>{t('settings.timezone')}</span>
				<select bind:value={timezone} class="vp-input w-full">
					<option value="Asia/Jakarta">Asia/Jakarta (WIB, UTC+7)</option>
					<option value="Asia/Makassar">Asia/Makassar (WITA, UTC+8)</option>
					<option value="Asia/Singapore">Asia/Singapore (UTC+8)</option>
					<option value="Europe/Berlin">Europe/Berlin (CET, UTC+1)</option>
					<option value="UTC">UTC</option>
				</select>
			</label>
		</div>

		<div class="grid grid-cols-1 gap-4 sm:grid-cols-2">
			<label class="block space-y-1.5 text-xs font-medium">
				<span>{t('settings.panelPort')} (Admin / WHM)</span>
				<input
					type="number"
					min="1024"
					max="65535"
					bind:value={panelPort}
					class="vp-input w-full font-mono"
				/>
				<span class="block text-[11px] font-normal" style="color: var(--text-muted);">
					Restrictable to Office IP / Tailscale VPN via Security Center.
				</span>
			</label>

			<label class="block space-y-1.5 text-xs font-medium">
				<span>Customer Hosting Portal Port (cPanel Mode)</span>
				<input
					type="number"
					min="1024"
					max="65535"
					bind:value={customerPortalPort}
					class="vp-input w-full font-mono"
				/>
				<span class="block text-[11px] font-normal" style="color: var(--text-muted);">
					Dedicated public HTTPS listener isolated from Admin port (default 2083).
				</span>
			</label>
		</div>

		<div class="flex justify-end pt-2">
			<button type="submit" class="vp-btn vp-btn-primary">
				<Save size={14} />
				{t('settings.saveSettings')}
			</button>
		</div>
	</form>
</div>
