<script lang="ts">
	import { goto } from '$app/navigation';
	import type { ServerConnectionMode } from '#lib/api/types';
	import Badge from '#lib/components/ui/Badge.svelte';
	import Modal from '#lib/components/ui/Modal.svelte';
	import PluginIcon from '#lib/components/ui/PluginIcon.svelte';
	import Skeleton from '#lib/components/ui/Skeleton.svelte';
	import { t } from '#lib/i18n/index.svelte';
	import { confirmStore } from '#lib/stores/confirm.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { toastStore } from '#lib/stores/toast.svelte';
	import { Check, Copy, Globe, Plus, Server, Trash2 } from '@lucide/svelte';

	let addOpen = $state(false);
	let name = $state('');
	let hostname = $state('');
	let ipv4 = $state('');
	let agentEndpoint = $state('');
	let agentToken = $state('');
	let region = $state('Singapore (sg-sin-1)');
	let os = $state('Ubuntu 24.04.2 LTS');
	let connectionMode = $state<ServerConnectionMode>('mtls-agent');

	const agentInstallCmd = $derived(
		`curl -fsSL https://raw.githubusercontent.com/supardi-net/vpanel/main/scripts/install.sh | sudo sh -s -- --agent --token "${agentToken.trim() || 'replace-with-64-char-token'}"`
	);

	function connectionLabel(mode: ServerConnectionMode): string {
		if (mode === 'local') return t('servers.connectionLocal');
		if (mode === 'ssh-tunnel') return t('servers.connectionSsh');
		return t('servers.connectionAgent');
	}

	function handleAddServer(e: SubmitEvent) {
		e.preventDefault();
		if (!name.trim()) return;
		if (panelStore.backendMode === 'live') {
			if (!agentEndpoint.trim()) return;
			panelStore.addServer({
				name,
				hostname: hostname.trim() || name.trim(),
				ipv4: ipv4.trim() || agentEndpoint.trim(),
				region,
				os,
				connectionMode,
				endpoint: agentEndpoint.trim(),
				bearerToken: agentToken.trim() || undefined
			});
			name = '';
			hostname = '';
			ipv4 = '';
			agentEndpoint = '';
			agentToken = '';
			addOpen = false;
			return;
		}
		if (!hostname.trim() || !ipv4.trim()) return;
		panelStore.addServer({
			name,
			hostname,
			ipv4,
			region,
			os,
			connectionMode
		});
		name = '';
		hostname = '';
		ipv4 = '';
		addOpen = false;
	}

	async function copyInstallCmd() {
		try {
			await navigator.clipboard.writeText(agentInstallCmd);
			toastStore.push('Agent install command copied', { tone: 'ok' });
		} catch {
			toastStore.push('Could not copy automatically', { tone: 'warn' });
		}
	}
</script>

<div class="space-y-6">
	<!-- Fleet Header -->
	<div class="flex flex-col justify-between gap-4 sm:flex-row sm:items-center">
		<div class="max-w-2xl">
			<h2 class="text-lg font-semibold tracking-tight">{t('servers.title')}</h2>
			<p class="mt-0.5 text-xs" style="color: var(--text-secondary);">
				{t('servers.subtitle')}
			</p>
		</div>

		<button
			type="button"
			class="vp-btn vp-btn-primary shrink-0 self-start sm:self-auto"
			onclick={() => (addOpen = true)}
		>
			<Plus size={15} />
			{t('servers.addServer')}
		</button>
	</div>

	<!-- Fleet Summary Stats -->
	<section class="grid grid-cols-1 gap-3 sm:grid-cols-3">
		<div class="vp-card flex items-center justify-between px-4 py-3.5">
			<span class="text-xs font-medium" style="color: var(--text-secondary);">
				{t('servers.totalNodes')}
			</span>
			<span class="font-mono text-lg font-semibold">{panelStore.servers.length}</span>
		</div>
		<div class="vp-card flex items-center justify-between px-4 py-3.5">
			<span class="text-xs font-medium" style="color: var(--text-secondary);">
				{t('servers.onlineNodes')}
			</span>
			<span class="font-mono text-lg font-semibold" style="color: var(--ok);">
				{panelStore.servers.filter((s) => s.status === 'online').length}
			</span>
		</div>
		<div class="vp-card flex items-center justify-between px-4 py-3.5">
			<span class="text-xs font-medium" style="color: var(--text-secondary);">
				{t('servers.totalPluginsAcrossFleet')}
			</span>
			<span class="font-mono text-lg font-semibold">{panelStore.totalFleetActivePlugins}</span>
		</div>
	</section>

	<!-- Server Node Cards -->
	<section class="grid grid-cols-1 gap-4 lg:grid-cols-2 xl:grid-cols-3">
		{#each panelStore.servers as srv (srv.id)}
			<article
				class="vp-card flex flex-col justify-between p-5 transition-colors"
				style={srv.id === panelStore.activeServerId
					? 'border-color: var(--accent); box-shadow: 0 0 0 1px var(--accent-border);'
					: undefined}
			>
				<div>
					<div class="flex items-start justify-between gap-3">
						<div class="flex items-start gap-3">
							<div
								class="flex size-10 shrink-0 items-center justify-center rounded-xl border"
								style={srv.id === panelStore.activeServerId
									? 'background: var(--accent-soft); border-color: var(--accent-border); color: var(--accent);'
									: 'background: var(--bg-surface-subtle); border-color: var(--border-subtle); color: var(--text-secondary);'}
							>
								<Server size={18} />
							</div>
							<div class="min-w-0">
								<h3 class="truncate text-sm font-semibold">{srv.name}</h3>
								<p class="truncate font-mono text-xs" style="color: var(--text-secondary);">
									{srv.system.hostname}
								</p>
							</div>
						</div>

						<Badge tone={srv.status === 'online' ? 'ok' : 'danger'} dot>
							{srv.status}
						</Badge>
					</div>

					<div
						class="mt-3 flex flex-wrap items-center gap-2 text-xs"
						style="color: var(--text-muted);"
					>
						<span class="font-mono">{srv.system.ipv4}</span>
						<span>·</span>
						<span class="inline-flex items-center gap-1">
							<Globe size={12} />
							{srv.system.region}
						</span>
						<Badge tone="neutral">{connectionLabel(srv.connectionMode)}</Badge>
					</div>

					<!-- Node Specs & Live Load -->
					<div class="mt-4 grid grid-cols-3 gap-2">
						<div class="vp-card-subtle p-2.5">
							<p class="text-[10px] uppercase" style="color: var(--text-muted);">CPU</p>
							<p class="mt-0.5 font-mono text-sm font-semibold">{srv.metrics.cpuPercent}%</p>
							<p class="text-[10px]" style="color: var(--text-muted);">{srv.system.cpuCores} vCPU</p>
						</div>
						<div class="vp-card-subtle p-2.5">
							<p class="text-[10px] uppercase" style="color: var(--text-muted);">RAM</p>
							<p class="mt-0.5 font-mono text-sm font-semibold">{srv.metrics.ramPercent}%</p>
							<p class="text-[10px]" style="color: var(--text-muted);">
								{srv.system.totalMemoryGb} GB
							</p>
						</div>
						<div class="vp-card-subtle p-2.5">
							<p class="text-[10px] uppercase" style="color: var(--text-muted);">Disk</p>
							<p class="mt-0.5 font-mono text-sm font-semibold">{srv.metrics.diskPercent}%</p>
							<p class="text-[10px]" style="color: var(--text-muted);">
								{srv.system.totalDiskGb} GB
							</p>
						</div>
					</div>

					<!-- Active Plugins on this Node -->
					<div class="mt-4">
						<p class="text-[11px] font-medium" style="color: var(--text-secondary);">
							{t('servers.pluginsCount', {
								count: srv.plugins.filter((p) => p.status === 'installed' && p.enabled).length
							})}
						</p>
						<div class="mt-1.5 flex flex-wrap gap-1.5">
							{#each srv.plugins.filter((p) => p.status === 'installed' && p.enabled) as plugin (plugin.id)}
								<span
									class="inline-flex items-center gap-1 rounded-md border px-2 py-0.5 text-[11px] font-medium"
									style="background: var(--bg-surface-subtle); border-color: var(--border-subtle); color: var(--text-primary);"
								>
									<PluginIcon icon={plugin.icon} size={11} />
									{plugin.shortName}
								</span>
							{:else}
								<span class="text-xs italic" style="color: var(--text-muted);">
									Core only ({srv.system.coreBinaryMb} MB)
								</span>
							{/each}
						</div>
					</div>
				</div>

				<!-- Footer Actions -->
				<div
					class="mt-5 flex items-center justify-between gap-2 border-t pt-3.5"
					style="border-color: var(--border-subtle);"
				>
					<span class="font-mono text-[11px]" style="color: var(--text-muted);">
						{srv.system.os}
					</span>

					<div class="flex items-center gap-1.5">
						{#if srv.connectionMode !== 'local'}
							<button
								type="button"
								class="vp-btn vp-btn-ghost p-1.5"
								style="color: var(--danger);"
								aria-label="{t('servers.removeServer')} {srv.name}"
								onclick={async () => {
									const ok = await confirmStore.ask({
										title: 'Remove Server Node from Fleet?',
										description:
											'Disconnects this VPS node from the vPanel Control Plane and revokes its stored agent token.',
										target: `${srv.name} (${srv.system.hostname})`,
										consequence:
											'Remote workloads keep running on the VPS, but you will need to re-pair the agent to manage it again.',
										confirmLabel: 'Hold to Remove Node',
										mode: 'hold'
									});
									if (ok) panelStore.removeServer(srv.id);
								}}
							>
								<Trash2 size={14} />
							</button>
						{/if}

						{#if srv.id === panelStore.activeServerId}
							<span
								class="inline-flex items-center gap-1 rounded-lg px-2.5 py-1.5 text-xs font-medium"
								style="background: var(--accent-soft); color: var(--accent);"
							>
								<Check size={13} />
								{t('servers.currentNode')}
							</span>
						{:else}
							<button
								type="button"
								class="vp-btn vp-btn-primary"
								onclick={() => {
									panelStore.selectServer(srv.id);
									void goto('/');
								}}
							>
								{t('servers.switchTo')}
							</button>
						{/if}
					</div>
				</div>
			</article>
		{/each}

		{#if panelStore.isSectionLoading('fleet')}
			<article class="vp-card flex flex-col justify-between p-5" aria-busy="true" data-testid="fleet-discovering-skeleton">
				<div class="space-y-4">
					<div class="flex items-start justify-between gap-3">
						<div class="flex items-center gap-3">
							<Skeleton class="size-10 rounded-xl" />
							<div class="space-y-1.5">
								<Skeleton class="h-4 w-36" />
								<Skeleton class="h-3 w-28" />
							</div>
						</div>
						<Skeleton class="h-5 w-16 rounded-full" />
					</div>
					<div class="grid grid-cols-3 gap-2">
						<Skeleton class="h-14 w-full rounded-lg" />
						<Skeleton class="h-14 w-full rounded-lg" />
						<Skeleton class="h-14 w-full rounded-lg" />
					</div>
					<p class="text-[11px]" style="color: var(--text-muted);">
						Syncing remote fleet nodes…
					</p>
				</div>
			</article>
		{/if}
	</section>
</div>

<!-- Add Server Modal -->
<Modal
	open={addOpen}
	title={t('servers.modalTitle')}
	subtitle={t('servers.modalSubtitle')}
	size="lg"
	onclose={() => (addOpen = false)}
>
	<form id="add-server-form" onsubmit={handleAddServer} class="space-y-4">
		{#if panelStore.backendMode === 'live'}
			<div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
				<label class="block space-y-1 text-xs font-medium">
					<span>{t('servers.fieldName')}</span>
					<!-- svelte-ignore a11y_autofocus -->
					<input
						type="text"
						required
						autofocus
						bind:value={name}
						placeholder="US West Edge Node"
						class="vp-input w-full"
					/>
				</label>
				<label class="block space-y-1 text-xs font-medium">
					<span>{t('servers.fieldRegion')}</span>
					<input type="text" bind:value={region} class="vp-input w-full" />
				</label>
			</div>

			<div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
				<label class="block space-y-1 text-xs font-medium">
					<span>Headless Agent Endpoint URL</span>
					<input
						type="url"
						required
						bind:value={agentEndpoint}
						placeholder="http://vpanel-edge-us:9443"
						class="vp-input w-full font-mono"
					/>
				</label>
				<label class="block space-y-1 text-xs font-medium">
					<span>Agent Bearer Token</span>
					<input
						type="password"
						bind:value={agentToken}
						placeholder="VPANEL_AGENT_TOKEN"
						class="vp-input w-full font-mono"
					/>
				</label>
			</div>
		{:else}
			<div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
				<label class="block space-y-1 text-xs font-medium">
					<span>{t('servers.fieldName')}</span>
					<!-- svelte-ignore a11y_autofocus -->
					<input
						type="text"
						required
						autofocus
						bind:value={name}
						placeholder="Tokyo App Node"
						class="vp-input w-full"
					/>
				</label>
				<label class="block space-y-1 text-xs font-medium">
					<span>{t('servers.fieldHostname')}</span>
					<input
						type="text"
						required
						bind:value={hostname}
						placeholder="app-tyo-04.vpanel.dev"
						class="vp-input w-full font-mono"
					/>
				</label>
			</div>

			<div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
				<label class="block space-y-1 text-xs font-medium">
					<span>{t('servers.fieldIp')}</span>
					<input
						type="text"
						required
						bind:value={ipv4}
						placeholder="139.162.88.24"
						class="vp-input w-full font-mono"
					/>
				</label>
				<label class="block space-y-1 text-xs font-medium">
					<span>{t('servers.fieldRegion')}</span>
					<input type="text" bind:value={region} class="vp-input w-full" />
				</label>
			</div>
		{/if}

		<div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
			<label class="block space-y-1 text-xs font-medium">
				<span>{t('servers.fieldOs')}</span>
				<select bind:value={os} class="vp-input w-full">
					<option value="Ubuntu 24.04.2 LTS">Ubuntu 24.04.2 LTS</option>
					<option value="Debian 12.8 (Bookworm)">Debian 12.8 (Bookworm)</option>
					<option value="Rocky Linux 9.5">Rocky Linux 9.5</option>
					<option value="Alpine Linux 3.21">Alpine Linux 3.21</option>
				</select>
			</label>
			<label class="block space-y-1 text-xs font-medium">
				<span>{t('servers.fieldConnection')}</span>
				<select bind:value={connectionMode} class="vp-input w-full">
					<option value="mtls-agent">{t('servers.connectionAgent')} (Recommended)</option>
					<option value="ssh-tunnel">{t('servers.connectionSsh')}</option>
				</select>
			</label>
		</div>

		<div class="space-y-1.5 pt-1">
			<span class="block text-xs font-medium" style="color: var(--text-secondary);">
				{t('servers.agentSnippetLabel')}
			</span>
			<div
				class="flex items-center justify-between gap-2 rounded-lg border px-3 py-2 font-mono text-[11px]"
				style="background: var(--bg-terminal); color: #e4e4e7; border-color: #27272a; color-scheme: dark;"
			>
				<code class="truncate">{agentInstallCmd}</code>
				<button
					type="button"
					class="shrink-0 rounded p-1 text-zinc-400 hover:text-zinc-100"
					aria-label="Copy install command"
					onclick={() => void copyInstallCmd()}
				>
					<Copy size={14} />
				</button>
			</div>
		</div>
	</form>

	{#snippet footer()}
		<button type="button" class="vp-btn vp-btn-secondary" onclick={() => (addOpen = false)}>
			{t('common.cancel')}
		</button>
		<button type="submit" form="add-server-form" class="vp-btn vp-btn-primary">
			<Plus size={14} />
			{t('servers.connectBtn')}
		</button>
	{/snippet}
</Modal>
