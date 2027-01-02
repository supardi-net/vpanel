<script lang="ts">
	import { untrack } from 'svelte';
	import { page } from '$app/state';
	import {
		fetchLiveDockerContainerLogs,
		inspectLiveDockerContainer,
		type LiveDockerContainerInspect
	} from '#lib/api/client';
	import type { DockerContainer } from '#lib/api/types';
	import Badge from '#lib/components/ui/Badge.svelte';
	import { confirmStore } from '#lib/stores/confirm.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import {
		ArrowLeft,
		Eye,
		EyeOff,
		FileText,
		HardDrive,
		KeyRound,
		Plus,
		RotateCw,
		Save,
		Shield,
		Trash2
	} from '@lucide/svelte';

	const nameParam = $derived(decodeURIComponent(page.params.name ?? ''));
	const container = $derived(
		panelStore.docker.containers.find((c) => c.name === nameParam) ?? null
	);

	let activeTab = $state<'logs' | 'env' | 'mounts' | 'limits'>('logs');
	let revealSecrets = $state(false);
	let inspectData = $state<LiveDockerContainerInspect | null>(null);
	let loadingInspect = $state(false);
	let liveLogs = $state<string[]>([]);
	let loadingLogs = $state(false);
	let autoRefreshLogs = $state(true);
	const displayedLogs = $derived(
		panelStore.backendMode === 'live' ? liveLogs : (container?.logs ?? [])
	);

	async function loadLiveLogs() {
		if (!container || panelStore.backendMode !== 'live' || panelStore.liveApiBase === null) return;
		loadingLogs = true;
		liveLogs = await fetchLiveDockerContainerLogs(
			panelStore.liveApiBase,
			container.id,
			untrack(() => panelStore.liveNodeId())
		);
		loadingLogs = false;
	}

	async function loadLiveInspect() {
		if (!container || panelStore.backendMode !== 'live' || panelStore.liveApiBase === null) return;
		loadingInspect = true;
		inspectData = await inspectLiveDockerContainer(
			panelStore.liveApiBase,
			container.id,
			untrack(() => panelStore.liveNodeId())
		);
		loadingInspect = false;
	}

	$effect(() => {
		if (activeTab === 'logs' && container && panelStore.backendMode === 'live') {
			untrack(() => void loadLiveLogs());
			if (autoRefreshLogs) {
				const timer = setInterval(() => {
					void loadLiveLogs();
				}, 3000);
				return () => clearInterval(timer);
			}
		}
	});

	$effect(() => {
		if ((activeTab === 'mounts' || activeTab === 'env') && container && panelStore.backendMode === 'live') {
			untrack(() => void loadLiveInspect());
		}
	});
	let newEnvKey = $state('');
	let newEnvVal = $state('');

	let memoryLimitMb = $state(256);
	let restartPolicy = $state<DockerContainer['restartPolicy']>('unless-stopped');
	let readOnlyRootFs = $state(true);
	let nonRootUser = $state(true);

	$effect(() => {
		if (container) {
			memoryLimitMb = container.memoryLimitMb;
			restartPolicy = container.restartPolicy;
			readOnlyRootFs = container.readOnlyRootFs;
			nonRootUser = container.nonRootUser;
		}
	});

	function handleAddEnv(e: SubmitEvent) {
		e.preventDefault();
		if (!container || !newEnvKey.trim()) return;
		const key = newEnvKey.trim().toUpperCase();
		const isSecret = /KEY|SECRET|PASS|TOKEN|URL/i.test(key);
		panelStore.updateDockerContainer(container.id, {
			envVars: [...container.envVars, { key, value: newEnvVal.trim(), secret: isSecret }]
		});
		newEnvKey = '';
		newEnvVal = '';
	}

	function handleSaveLimits(e: SubmitEvent) {
		e.preventDefault();
		if (!container) return;
		panelStore.updateDockerContainer(container.id, {
			memoryLimitMb: Number(memoryLimitMb) || 256,
			restartPolicy,
			readOnlyRootFs,
			nonRootUser
		});
	}
</script>

{#if !container}
	<div class="vp-card p-10 text-center">
		<p class="text-sm font-semibold">Container not found</p>
		<a href="/plugins/docker-engine" class="vp-btn vp-btn-primary mt-4">
			<ArrowLeft size={14} />
			Back to Containers
		</a>
	</div>
{:else}
	<div class="space-y-5">
		<div class="flex flex-col justify-between gap-3 sm:flex-row sm:items-center">
			<div class="space-y-1">
				<div class="flex items-center gap-2 text-xs" style="color: var(--text-muted);">
					<a href="/plugins/docker-engine" class="inline-flex items-center gap-1 hover:underline">
						<ArrowLeft size={13} />
						Containers
					</a>
					<span>/</span>
					<span class="font-mono" style="color: var(--text-primary);">{container.name}</span>
				</div>
				<div class="flex items-center gap-2">
					<h3 class="font-mono text-base font-semibold">{container.name}</h3>
					<Badge tone={container.status === 'running' ? 'ok' : 'neutral'} dot>
						{container.status}
					</Badge>
					<span class="font-mono text-xs" style="color: var(--text-muted);">{container.image}</span>
				</div>
			</div>

			<button
				type="button"
				class="vp-btn vp-btn-secondary self-start sm:self-auto"
				onclick={() => panelStore.controlDockerContainer(container.id, 'restart')}
			>
				<RotateCw size={14} />
				Restart Container
			</button>
		</div>

		<div
			class="inline-flex flex-wrap rounded-lg border p-0.5 text-xs"
			style="background: var(--bg-surface-subtle); border-color: var(--border-subtle);"
			role="tablist"
		>
			{#each [
				{ id: 'logs', label: 'Live Logs', icon: FileText },
				{ id: 'env', label: `Env & Secrets (${inspectData ? inspectData.env.length : container.envVars.length})`, icon: KeyRound },
				{ id: 'mounts', label: `Mounts & Networks`, icon: HardDrive },
				{ id: 'limits', label: 'Limits & Security', icon: Shield }
			] as tab (tab.id)}
				<button
					type="button"
					role="tab"
					aria-selected={activeTab === tab.id}
					onclick={() => (activeTab = tab.id as typeof activeTab)}
					class="inline-flex items-center gap-1.5 rounded-md px-3 py-1.5 font-medium"
					style={activeTab === tab.id
						? 'background: var(--bg-surface); color: var(--text-primary); box-shadow: var(--shadow-sm);'
						: 'color: var(--text-secondary);'}
				>
					<tab.icon size={13} />
					{tab.label}
				</button>
			{/each}
		</div>

		{#if activeTab === 'logs'}
			<div class="space-y-2.5">
				{#if panelStore.backendMode === 'live'}
					<div class="flex flex-wrap items-center justify-between gap-2 text-xs">
						<span style="color: var(--text-muted);">
							Showing last {displayedLogs.length} line(s) from Docker daemon
						</span>
						<div class="flex items-center gap-3">
							<label class="inline-flex items-center gap-1.5 cursor-pointer" style="color: var(--text-secondary);">
								<input type="checkbox" bind:checked={autoRefreshLogs} />
								Auto-refresh (3s)
							</label>
							<button
								type="button"
								class="vp-btn vp-btn-secondary px-2.5 py-1 text-xs"
								disabled={loadingLogs}
								onclick={() => void loadLiveLogs()}
							>
								<RotateCw size={12} class={loadingLogs ? 'animate-spin' : ''} />
								Refresh
							</button>
						</div>
					</div>
				{/if}
				<div
					class="max-h-[520px] overflow-auto rounded-xl border p-4 font-mono text-xs leading-relaxed"
					style="background: var(--bg-terminal); color: #e4e4e7; border-color: #27272a; color-scheme: dark;"
				>
					{#if loadingLogs && displayedLogs.length === 0}
						<div class="py-4 text-center" style="color: #a1a1aa;">Loading container logs…</div>
					{:else if displayedLogs.length === 0}
						<div class="py-4 text-center" style="color: #a1a1aa;">No log output yet.</div>
					{:else}
						{#each displayedLogs as line, idx (idx)}
							<div class="whitespace-pre-wrap break-all py-0.5">{line}</div>
						{/each}
					{/if}
				</div>
			</div>
		{:else if activeTab === 'mounts'}
			<div class="space-y-4">
				<div class="vp-card p-4 text-xs space-y-2">
					<div class="flex items-center justify-between">
						<h4 class="font-semibold">Live Container Mounts &amp; Networks</h4>
						{#if panelStore.backendMode === 'live'}
							<button
								type="button"
								class="vp-btn vp-btn-secondary px-2.5 py-1 text-xs"
								disabled={loadingInspect}
								onclick={() => void loadLiveInspect()}
							>
								<RotateCw size={12} class={loadingInspect ? 'animate-spin' : ''} />
								Inspect
							</button>
						{/if}
					</div>
					{#if inspectData}
						<div class="flex flex-wrap gap-2">
							<Badge tone="info">User: {inspectData.user || 'root'}</Badge>
							<Badge tone="neutral">Restart: {inspectData.restartPolicy}</Badge>
							{#each inspectData.networks as net (net)}
								<Badge tone="ok">Net: {net}</Badge>
							{/each}
						</div>
						<div class="space-y-1.5 pt-2">
							{#if inspectData.mounts.length === 0}
								<p style="color: var(--text-muted);">No mounted volumes or bind mounts.</p>
							{:else}
								{#each inspectData.mounts as m, idx (idx)}
									<div
										class="rounded-lg border p-2.5 font-mono text-[11px]"
										style="background: var(--bg-surface-subtle); border-color: var(--border-subtle);"
									>
										<span class="font-semibold">{m.destination}</span>
										<span style="color: var(--text-muted);"> ← {m.source} ({m.type}, {m.rw ? 'rw' : 'ro'})</span>
									</div>
								{/each}
							{/if}
						</div>
					{:else}
						<p style="color: var(--text-secondary);">
							Networks: <span class="font-mono">vpanel-fleet</span> · Mounts inspected live from <code class="font-mono">/var/run/docker.sock</code> when connected to a live daemon.
						</p>
					{/if}
				</div>
			</div>
		{:else if activeTab === 'env'}
			<div class="space-y-4">
				<div class="flex flex-wrap items-center justify-between gap-2">
					<form onsubmit={handleAddEnv} class="flex flex-wrap items-center gap-2">
						<input
							type="text"
							bind:value={newEnvKey}
							placeholder="API_SECRET"
							class="vp-input w-40 font-mono text-xs"
						/>
						<input
							type="text"
							bind:value={newEnvVal}
							placeholder="value"
							class="vp-input w-48 font-mono text-xs"
						/>
						<button type="submit" class="vp-btn vp-btn-primary">
							<Plus size={13} />
							Add Var
						</button>
					</form>

					<button
						type="button"
						class="vp-btn vp-btn-secondary"
						onclick={() => (revealSecrets = !revealSecrets)}
					>
						{#if revealSecrets}
							<EyeOff size={14} /> Hide Secrets
						{:else}
							<Eye size={14} /> Reveal Secrets
						{/if}
					</button>
				</div>

				<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
				<div tabindex="0" role="region" aria-label="Environment variables" class="vp-table-wrapper">
					<table class="vp-table">
						<thead>
							<tr>
								<th>Key</th>
								<th>Value</th>
								<th class="text-right">Action</th>
							</tr>
						</thead>
						<tbody>
							{#each container.envVars as env (env.key)}
								<tr>
									<th scope="row" class="font-mono text-xs">{env.key}</th>
									<td class="font-mono text-xs" style="color: var(--text-secondary);">
										{env.secret && !revealSecrets ? '••••••••••••••••' : env.value}
									</td>
									<td>
										<div class="flex justify-end">
											<button
												type="button"
												class="vp-btn vp-btn-ghost p-1.5"
												style="color: var(--danger);"
												aria-label="Remove {env.key}"
												onclick={async () => {
													const ok = await confirmStore.ask({
														title: 'Remove Environment Variable?',
														description: `Removes ${env.key} from container ${container.name}.`,
														target: env.key,
														confirmLabel: 'Remove Variable'
													});
													if (ok) {
														panelStore.updateDockerContainer(container.id, {
															envVars: container.envVars.filter((x) => x.key !== env.key)
														});
													}
												}}
											>
												<Trash2 size={13} />
											</button>
										</div>
									</td>
								</tr>
							{/each}
						</tbody>
					</table>
				</div>
			</div>
		{:else}
			<form onsubmit={handleSaveLimits} class="vp-card space-y-4 p-5">
				<div class="grid grid-cols-1 gap-4 sm:grid-cols-2">
					<label class="block space-y-1.5 text-xs font-medium">
						<span>Memory Limit (MB)</span>
						<input type="number" min="64" max="16384" bind:value={memoryLimitMb} class="vp-input w-full font-mono" />
					</label>
					<label class="block space-y-1.5 text-xs font-medium">
						<span>Restart Policy</span>
						<select bind:value={restartPolicy} class="vp-input w-full font-mono">
							<option value="unless-stopped">unless-stopped</option>
							<option value="always">always</option>
							<option value="no">no</option>
						</select>
					</label>
				</div>

				<div class="space-y-2.5 text-xs">
					<label class="flex items-center gap-2">
						<input type="checkbox" bind:checked={nonRootUser} class="size-4 accent-indigo-500" />
						<span>Run as non-root user (`no-new-privileges`)</span>
					</label>
					<label class="flex items-center gap-2">
						<input type="checkbox" bind:checked={readOnlyRootFs} class="size-4 accent-indigo-500" />
						<span>Read-only root filesystem</span>
					</label>
				</div>

				<div class="flex justify-end">
					<button type="submit" class="vp-btn vp-btn-primary">
						<Save size={14} />
						Save Policy
					</button>
				</div>
			</form>
		{/if}
	</div>
{/if}
