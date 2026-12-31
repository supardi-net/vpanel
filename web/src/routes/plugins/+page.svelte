<script lang="ts">
	import {
		fetchLivePluginRegistryStatus,
		syncLivePluginRegistry,
		type LivePluginRegistryStatus
	} from '#lib/api/client';
	import type { PluginCategory, PluginManifest } from '#lib/api/types';
	import Badge from '#lib/components/ui/Badge.svelte';
	import Modal from '#lib/components/ui/Modal.svelte';
	import PluginIcon from '#lib/components/ui/PluginIcon.svelte';
	import Skeleton from '#lib/components/ui/Skeleton.svelte';
	import { t, type TranslationKey } from '#lib/i18n/index.svelte';
	import { confirmStore } from '#lib/stores/confirm.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { toastStore } from '#lib/stores/toast.svelte';
	import {
		ArrowUpCircle,
		CheckCircle2,
		Download,
		ExternalLink,
		FolderLock,
		HardDrive,
		Info,
		PackageCheck,
		Power,
		RefreshCw,
		RotateCcw,
		Search,
		ShieldAlert,
		ShieldCheck,
		Trash2
	} from '@lucide/svelte';

	let searchQuery = $state('');
	let statusFilter = $state<'all' | 'installed' | 'available' | 'updates'>('all');
	let categoryFilter = $state<'all' | PluginCategory>('all');
	let inspectingId = $state<string | null>(null);
	let reviewingUpdateId = $state<string | null>(null);
	let approvedPermDiff = $state(false);
	let registryStatus = $state<LivePluginRegistryStatus | null>(null);
	let syncingRegistry = $state(false);

	$effect(() => {
		const isLive = panelStore.backendMode === 'live' && panelStore.liveApiBase !== null;
		const srv = panelStore.activeServerId;
		if (isLive && srv && panelStore.liveApiBase !== null) {
			void fetchLivePluginRegistryStatus(panelStore.liveApiBase, panelStore.liveNodeId()).then(
				(st) => {
					if (st) registryStatus = st;
				}
			);
		}
	});

	async function handleSyncRegistry() {
		if (syncingRegistry) return;
		syncingRegistry = true;
		try {
			if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null) {
				const res = await syncLivePluginRegistry(
					panelStore.liveApiBase,
					{
						registryUrl: panelStore.settings.registryUrl,
						channel: panelStore.settings.registryChannel
					},
					panelStore.liveNodeId()
				);
				if (res.status) registryStatus = res.status;
				if (res.ok) {
					await panelStore.refreshLiveServer(panelStore.activeServerId);
					toastStore.push('Plugin registry synced', {
						description: res.message,
						tone: 'ok'
					});
				} else {
					toastStore.push('Registry sync failed (using local catalog)', {
						description: res.message,
						tone: 'warn'
					});
				}
			} else {
				registryStatus = {
					registryUrl: panelStore.settings.registryUrl,
					channel: panelStore.settings.registryChannel,
					source: 'remote-verified',
					lastSyncedAt: 'Just now',
					pluginCount: panelStore.plugins.length,
					signatureVerified: true,
					publicKeyFingerprint: 'ed25519-official'
				};
				toastStore.push('Plugin catalog synced (preview)', { tone: 'ok' });
			}
		} finally {
			syncingRegistry = false;
		}
	}

	const inspectingPlugin = $derived(
		inspectingId ? panelStore.getPlugin(inspectingId) ?? null : null
	);

	const reviewingUpdatePlugin = $derived(
		reviewingUpdateId ? panelStore.getPlugin(reviewingUpdateId) ?? null : null
	);

	const updateHasNewPerms = $derived.by(() => {
		const added = reviewingUpdatePlugin?.pendingUpdate?.addedPermissions;
		if (!added) return false;
		return (
			(added.filesystem?.length ?? 0) > 0 ||
			(added.systemdUnits?.length ?? 0) > 0 ||
			(added.networkPorts?.length ?? 0) > 0
		);
	});

	function openUpdateReview(id: string) {
		inspectingId = null;
		approvedPermDiff = false;
		reviewingUpdateId = id;
	}

	function confirmAtomicUpdate() {
		if (!reviewingUpdatePlugin) return;
		if (updateHasNewPerms && !approvedPermDiff) return;
		const id = reviewingUpdatePlugin.id;
		reviewingUpdateId = null;
		approvedPermDiff = false;
		void panelStore.updatePlugin(id);
	}

	const categories: Array<{ id: 'all' | PluginCategory; labelKey: TranslationKey }> = [
		{ id: 'all', labelKey: 'plugins.cat.all' },
		{ id: 'mail', labelKey: 'plugins.cat.mail' },
		{ id: 'web', labelKey: 'plugins.cat.web' },
		{ id: 'database', labelKey: 'plugins.cat.database' },
		{ id: 'containers', labelKey: 'plugins.cat.containers' },
		{ id: 'network', labelKey: 'plugins.cat.network' },
		{ id: 'backup', labelKey: 'plugins.cat.backup' },
		{ id: 'security', labelKey: 'plugins.cat.security' }
	];

	const filteredPlugins = $derived.by(() => {
		const q = searchQuery.trim().toLowerCase();
		return panelStore.plugins.filter((p) => {
			if (statusFilter === 'installed' && p.status !== 'installed' && p.status !== 'updating') {
				return false;
			}
			if (
				statusFilter === 'available' &&
				p.status !== 'available' &&
				p.status !== 'downloading' &&
				p.status !== 'installing'
			) {
				return false;
			}
			if (
				statusFilter === 'updates' &&
				!(p.status === 'installed' && p.version !== p.latestVersion)
			) {
				return false;
			}
			if (categoryFilter !== 'all' && p.category !== categoryFilter) {
				return false;
			}
			if (q) {
				const haystack = `${p.name} ${p.tagline} ${p.description} ${p.category} ${p.id}`.toLowerCase();
				if (!haystack.includes(q)) return false;
			}
			return true;
		});
	});

	function isBusy(p: PluginManifest): boolean {
		return (
			p.status === 'downloading' ||
			p.status === 'installing' ||
			p.status === 'updating' ||
			p.status === 'uninstalling'
		);
	}

	function handleInstallConfirm(id: string) {
		inspectingId = null;
		void panelStore.installPlugin(id);
	}

	async function handleUninstallConfirm(id: string) {
		const targetPlugin = panelStore.getPlugin(id);
		inspectingId = null;
		const ok = await confirmStore.ask({
			title: `Uninstall ${targetPlugin?.name ?? id}?`,
			description:
				'Stops the plugin sidecar daemon and removes its signed .vpkg package from this server node.',
			target: targetPlugin ? `${targetPlugin.name} (v${targetPlugin.version})` : id,
			consequence:
				'All management UI routes and sidecar APIs for this plugin will become unavailable immediately.',
			confirmLabel: 'Hold to Uninstall',
			mode: 'hold'
		});
		if (ok) void panelStore.uninstallPlugin(id);
	}

	async function handleRollbackConfirm(plugin: PluginManifest) {
		if (!plugin.previousVersion) return;
		const ok = await confirmStore.ask({
			title: `Rollback ${plugin.name}?`,
			description:
				'Atomically restores the previous plugin release snapshot and restarts the sidecar.',
			target: `v${plugin.version} → v${plugin.previousVersion}`,
			confirmLabel: `Rollback to v${plugin.previousVersion}`,
			tone: 'warn'
		});
		if (ok) void panelStore.rollbackPlugin(plugin.id);
	}
</script>

<div class="space-y-6">
	<!-- Summary Banner -->
	<section class="vp-card p-5">
		<div class="flex flex-col justify-between gap-4 lg:flex-row lg:items-center">
			<div class="max-w-2xl">
				<div class="flex flex-wrap items-center gap-2">
					<Badge tone="accent">{t('plugins.badge')}</Badge>
					<Badge
						tone={registryStatus?.source === 'remote-verified'
							? 'ok'
							: registryStatus?.source === 'remote-cached' || registryStatus?.source === 'remote-unsigned'
								? 'info'
								: 'neutral'}
					>
						{#if registryStatus?.source === 'remote-verified'}
							Remote Signed ({registryStatus.channel})
						{:else if registryStatus?.source === 'remote-cached'}
							Remote Cached ({registryStatus.channel})
						{:else if registryStatus?.source === 'remote-unsigned'}
							Remote Synced ({registryStatus.channel})
						{:else}
							Registry: {panelStore.settings.registryChannel}
						{/if}
					</Badge>
					<button
						type="button"
						class="vp-btn vp-btn-ghost px-2 py-0.5 text-[11px]"
						disabled={syncingRegistry}
						onclick={() => void handleSyncRegistry()}
					>
						<RefreshCw size={11} class={syncingRegistry ? 'animate-spin' : ''} />
						{syncingRegistry ? 'Syncing...' : 'Sync Registry'}
					</button>
					{#if registryStatus?.lastSyncedAt}
						<span class="font-mono text-[11px]" style="color: var(--text-muted);">
							Synced {registryStatus.lastSyncedAt}
						</span>
					{/if}
				</div>
				<h2 class="mt-2 text-lg font-semibold tracking-tight">{t('plugins.title')}</h2>
				<p class="mt-1 text-sm" style="color: var(--text-secondary);">
					{t('plugins.subtitlePrefix')}
					<span class="font-mono font-medium">{panelStore.system.coreBinaryMb} MB</span>.
					{t('plugins.subtitleSuffix')}
				</p>
			</div>

			<div class="grid grid-cols-3 gap-3 text-center sm:w-auto">
				<div class="vp-card-subtle px-3.5 py-2.5">
					<p class="font-mono text-lg font-semibold">{panelStore.installedPlugins.length}</p>
					<p class="text-[11px]" style="color: var(--text-secondary);">
						{t('plugins.statInstalled')}
					</p>
				</div>
				<div class="vp-card-subtle px-3.5 py-2.5">
					<p class="font-mono text-lg font-semibold">{panelStore.activePlugins.length}</p>
					<p class="text-[11px]" style="color: var(--text-secondary);">{t('plugins.statActive')}</p>
				</div>
				<div class="vp-card-subtle px-3.5 py-2.5">
					<p class="font-mono text-lg font-semibold">{panelStore.totalPluginDiskMb.toFixed(0)} MB</p>
					<p class="text-[11px]" style="color: var(--text-secondary);">{t('plugins.statDisk')}</p>
				</div>
			</div>
		</div>
	</section>

	<!-- Filter & Search Bar -->
	<section class="flex flex-col gap-3">
		<div class="flex flex-col justify-between gap-3 sm:flex-row sm:items-center">
			<div class="relative flex-1 sm:max-w-sm">
				<Search
					size={15}
					class="pointer-events-none absolute top-1/2 left-3 -translate-y-1/2"
					style="color: var(--text-muted);"
				/>
				<input
					type="search"
					bind:value={searchQuery}
					placeholder={t('plugins.searchPlaceholder')}
					aria-label={t('plugins.searchAria')}
					class="vp-input w-full pl-9"
				/>
			</div>

			<div
				class="inline-flex rounded-lg border p-0.5 text-xs"
				style="background: var(--bg-surface-subtle); border-color: var(--border-subtle);"
				role="tablist"
				aria-label="Filter plugin status"
			>
				{#each [
					{ id: 'all', label: t('plugins.tabAll', { count: panelStore.plugins.length }) },
					{
						id: 'installed',
						label: t('plugins.tabInstalled', { count: panelStore.installedPlugins.length })
					},
					{
						id: 'available',
						label: t('plugins.tabAvailable', {
							count: panelStore.plugins.length - panelStore.installedPlugins.length
						})
					},
					{
						id: 'updates',
						label: t('plugins.tabUpdates', { count: panelStore.updatesAvailableCount })
					}
				] as tab (tab.id)}
					<button
						type="button"
						role="tab"
						aria-selected={statusFilter === tab.id}
						onclick={() => (statusFilter = tab.id as typeof statusFilter)}
						class="rounded-md px-2.5 py-1.5 font-medium transition-colors"
						style={statusFilter === tab.id
							? 'background: var(--bg-surface); color: var(--text-primary); box-shadow: var(--shadow-sm);'
							: 'color: var(--text-secondary);'}
					>
						{tab.label}
					</button>
				{/each}
			</div>
		</div>

		<div class="flex flex-wrap items-center gap-1.5">
			{#each categories as cat (cat.id)}
				<button
					type="button"
					onclick={() => (categoryFilter = cat.id)}
					class="rounded-full border px-3 py-1 text-xs font-medium transition-colors"
					style={categoryFilter === cat.id
						? 'background: var(--accent-soft); color: var(--accent); border-color: var(--accent-border);'
						: 'background: var(--bg-surface); color: var(--text-secondary); border-color: var(--border-subtle);'}
				>
					{t(cat.labelKey)}
				</button>
			{/each}
		</div>
	</section>

	<!-- Plugin Cards Grid -->
	{#if panelStore.isLoadingPlugins}
		<section
			class="grid grid-cols-1 gap-4 md:grid-cols-2 xl:grid-cols-3"
			aria-busy="true"
			data-testid="marketplace-plugins-skeleton"
		>
			{#each [1, 2, 3, 4, 5, 6] as item (item)}
				<div class="vp-card space-y-4 p-5">
					<div class="flex items-start justify-between gap-3">
						<div class="flex items-center gap-3">
							<Skeleton class="size-10 rounded-xl" />
							<div class="space-y-1.5">
								<Skeleton class="h-4 w-32" />
								<Skeleton class="h-3 w-24" />
							</div>
						</div>
						<Skeleton class="h-5 w-16 rounded-full" />
					</div>
					<Skeleton class="h-10 w-full" />
					<div class="flex justify-between border-t pt-3" style="border-color: var(--border-subtle);">
						<Skeleton class="h-7 w-24" />
						<Skeleton class="h-8 w-20 rounded-lg" />
					</div>
				</div>
			{/each}
		</section>
	{:else if filteredPlugins.length === 0}
		<div class="vp-card flex flex-col items-center justify-center p-12 text-center">
			<p class="text-sm font-medium">{t('plugins.noMatch')}</p>
			<button
				type="button"
				class="vp-btn vp-btn-secondary mt-3"
				onclick={() => {
					searchQuery = '';
					statusFilter = 'all';
					categoryFilter = 'all';
				}}
			>
				{t('plugins.resetFilter')}
			</button>
		</div>
	{:else}
		<section class="grid grid-cols-1 gap-4 md:grid-cols-2 xl:grid-cols-3">
			{#each filteredPlugins as plugin (plugin.id)}
				<article class="vp-card flex flex-col justify-between p-5">
					<div>
						<div class="flex items-start justify-between gap-3">
							<div class="flex min-w-0 flex-1 items-center gap-3">
								<div
									class="flex size-10 shrink-0 items-center justify-center rounded-xl border"
									style="background: var(--bg-surface-subtle); border-color: var(--border-subtle); color: var(--accent);"
								>
									<PluginIcon icon={plugin.icon} size={20} />
								</div>
								<div class="min-w-0 flex-1">
									<div class="flex items-center gap-1.5 min-w-0">
										<h3 class="truncate text-sm font-semibold">{plugin.name}</h3>
										{#if plugin.verified}
											<span class="shrink-0" title="Verified Ed25519 signature" style="color: var(--ok);">
												<ShieldCheck size={14} />
											</span>
										{/if}
									</div>
									<p class="truncate font-mono text-[11px]" style="color: var(--text-muted);">
										v{plugin.version} · {plugin.author}
									</p>
								</div>
							</div>

							<div class="shrink-0">
								{#if plugin.status === 'installed'}
									{#if plugin.enabled}
										<Badge tone="ok" dot>{t('common.active')}</Badge>
									{:else}
										<Badge tone="warn">{t('common.disabled')}</Badge>
									{/if}
								{:else if isBusy(plugin)}
									<Badge tone="info" dot>{t('common.working')}</Badge>
								{:else}
									<Badge tone="neutral">{t('common.available')}</Badge>
								{/if}
							</div>
						</div>

						<p class="mt-3 text-xs leading-relaxed" style="color: var(--text-secondary);">
							{plugin.tagline}
						</p>

						<!-- Footprint Pills -->
						<div
							class="mt-4 flex flex-wrap items-center gap-x-3 gap-y-1 font-mono text-[11px]"
							style="color: var(--text-muted);"
						>
							<span class="inline-flex items-center gap-1">
								<Download size={12} />
								{plugin.downloadSizeMb} MB
							</span>
							<span class="inline-flex items-center gap-1">
								<HardDrive size={12} />
								{t('plugins.diskLabel', { mb: plugin.installedSizeMb })}
							</span>
							<span>{t('plugins.ramLabel', { mb: plugin.memoryFootprintMb })}</span>
						</div>

						{#if plugin.status === 'installed' && plugin.version !== plugin.latestVersion}
							<div
								class="mt-3 flex items-center justify-between gap-2 rounded-lg border px-3 py-2 text-xs"
								style="background: var(--accent-soft); border-color: var(--accent-border); color: var(--accent);"
							>
								<span class="font-medium">
									{t('plugins.updateAvailable', { version: plugin.latestVersion })}
									{#if plugin.pendingUpdate?.addedPermissions}
										<span class="ml-1 font-mono text-[10px] opacity-80">(+perms)</span>
									{/if}
								</span>
								<button
									type="button"
									class="font-semibold underline shrink-0"
									onclick={() => openUpdateReview(plugin.id)}
								>
									Review &amp; Update
								</button>
							</div>
						{:else if plugin.status === 'installed' && plugin.previousVersion}
							<div
								class="mt-3 flex items-center justify-between gap-2 rounded-lg border px-3 py-1.5 text-[11px]"
								style="background: var(--bg-surface-subtle); border-color: var(--border-subtle); color: var(--text-secondary);"
							>
								<span class="font-mono">Previous release v{plugin.previousVersion} kept</span>
								<button
									type="button"
									class="inline-flex items-center gap-1 font-semibold hover:underline"
									style="color: var(--warn);"
									onclick={() => void handleRollbackConfirm(plugin)}
								>
									<RotateCcw size={11} />
									Rollback
								</button>
							</div>
						{/if}

						{#if isBusy(plugin)}
							<div class="mt-4 space-y-1.5">
								<div class="flex items-center justify-between text-xs">
									<span class="truncate" style="color: var(--text-secondary);">
										{plugin.statusText ?? t('common.working')}
									</span>
									<span class="font-mono text-[11px]">{plugin.progress}%</span>
								</div>
								<div
									class="h-1.5 w-full overflow-hidden rounded-full"
									style="background: var(--bg-surface-subtle);"
								>
									<div
										class="h-full rounded-full transition-all duration-300"
										style="width: {plugin.progress}%; background: var(--accent);"
									></div>
								</div>
							</div>
						{/if}
					</div>

					<!-- Actions Footer -->
					<div
						class="mt-5 flex flex-wrap items-center justify-between gap-2 border-t pt-3.5"
						style="border-color: var(--border-subtle);"
					>
						<button
							type="button"
							class="vp-btn vp-btn-ghost px-2 py-1.5 text-xs"
							onclick={() => (inspectingId = plugin.id)}
						>
							{t('plugins.detailsPermissions')}
						</button>

						<div class="flex items-center gap-1.5">
							{#if plugin.status === 'available'}
								<button
									type="button"
									class="vp-btn vp-btn-primary"
									onclick={() => (inspectingId = plugin.id)}
								>
									<Download size={14} />
									{t('plugins.install')}
								</button>
							{:else if plugin.status === 'installed'}
								<button
									type="button"
									class="vp-btn vp-btn-secondary px-2.5"
									onclick={() => panelStore.togglePluginEnabled(plugin.id)}
								>
									<Power size={14} />
									{plugin.enabled ? t('plugins.disable') : t('plugins.enable')}
								</button>
								{#if plugin.enabled}
									<a href="/plugins/{plugin.id}" class="vp-btn vp-btn-primary px-2.5">
										<span>{t('common.open')}</span>
										<ExternalLink size={13} />
									</a>
								{/if}
							{/if}
						</div>
					</div>
				</article>
			{/each}
		</section>
	{/if}
</div>

<!-- Native <dialog> Modal: Inspect Permissions & Install/Uninstall -->
<Modal
	open={inspectingPlugin !== null}
	title={inspectingPlugin?.name ?? ''}
	subtitle={inspectingPlugin
		? `v${inspectingPlugin.version} · ${inspectingPlugin.author} · ${inspectingPlugin.downloadSizeMb} MB`
		: undefined}
	size="lg"
	onclose={() => (inspectingId = null)}
>
	{#if inspectingPlugin}
		<div class="space-y-5">
			<p class="text-sm leading-relaxed" style="color: var(--text-secondary);">
				{inspectingPlugin.description}
			</p>

			<div class="grid grid-cols-2 gap-3 sm:grid-cols-4">
				<div class="vp-card-subtle p-3">
					<p class="text-[11px]" style="color: var(--text-muted);">{t('plugins.modalDownload')}</p>
					<p class="mt-0.5 font-mono text-sm font-semibold">{inspectingPlugin.downloadSizeMb} MB</p>
				</div>
				<div class="vp-card-subtle p-3">
					<p class="text-[11px]" style="color: var(--text-muted);">{t('plugins.modalDisk')}</p>
					<p class="mt-0.5 font-mono text-sm font-semibold">
						{inspectingPlugin.installedSizeMb} MB
					</p>
				</div>
				<div class="vp-card-subtle p-3">
					<p class="text-[11px]" style="color: var(--text-muted);">{t('plugins.modalRam')}</p>
					<p class="mt-0.5 font-mono text-sm font-semibold">
						~{inspectingPlugin.memoryFootprintMb} MB
					</p>
				</div>
				<div class="vp-card-subtle p-3">
					<p class="text-[11px]" style="color: var(--text-muted);">{t('plugins.modalSignature')}</p>
					<p
						class="mt-0.5 inline-flex items-center gap-1 text-xs font-semibold"
						style="color: var(--ok);"
					>
						<CheckCircle2 size={13} /> Ed25519
					</p>
				</div>
			</div>

			<div class="space-y-2.5">
				<h2
					class="flex items-center gap-1.5 text-xs font-semibold tracking-wider uppercase"
					style="color: var(--text-secondary);"
				>
					<FolderLock size={14} />
					{t('plugins.modalPermissionsHeading')}
				</h2>
				<div class="vp-card-subtle divide-y text-xs" style="border-color: var(--border-subtle);">
					<div class="grid grid-cols-1 gap-1 p-3 sm:grid-cols-3">
						<span class="font-medium" style="color: var(--text-secondary);">
							{t('plugins.permFilesystem')}
						</span>
						<span class="font-mono sm:col-span-2">
							{inspectingPlugin.permissions.filesystem.join(', ')}
						</span>
					</div>
					<div class="grid grid-cols-1 gap-1 p-3 sm:grid-cols-3">
						<span class="font-medium" style="color: var(--text-secondary);">
							{t('plugins.permSystemd')}
						</span>
						<span class="font-mono sm:col-span-2">
							{inspectingPlugin.permissions.systemdUnits.join(', ')}
						</span>
					</div>
					<div class="grid grid-cols-1 gap-1 p-3 sm:grid-cols-3">
						<span class="font-medium" style="color: var(--text-secondary);">
							{t('plugins.permPorts')}
						</span>
						<span class="font-mono sm:col-span-2">
							{inspectingPlugin.permissions.networkPorts.length > 0
								? inspectingPlugin.permissions.networkPorts.join(', ')
								: t('plugins.permNoPorts')}
						</span>
					</div>
					<div class="grid grid-cols-1 gap-1 p-3 sm:grid-cols-3">
						<span class="font-medium" style="color: var(--text-secondary);">
							{t('plugins.permOsPackages')}
						</span>
						<span class="font-mono sm:col-span-2">
							{inspectingPlugin.permissions.osPackages.join(', ')}
						</span>
					</div>
				</div>
			</div>
		</div>
	{/if}

	{#snippet footer()}
		{#if inspectingPlugin}
			<button type="button" class="vp-btn vp-btn-secondary" onclick={() => (inspectingId = null)}>
				{t('common.close')}
			</button>

			{#if inspectingPlugin.status === 'available'}
				<!-- svelte-ignore a11y_autofocus -->
				<button
					type="button"
					class="vp-btn vp-btn-primary"
					autofocus
					onclick={() => handleInstallConfirm(inspectingPlugin.id)}
				>
					<Download size={14} />
					{t('plugins.approveInstall', { mb: inspectingPlugin.downloadSizeMb })}
				</button>
			{:else if inspectingPlugin.status === 'installed'}
				{#if inspectingPlugin.version !== inspectingPlugin.latestVersion}
					<button
						type="button"
						class="vp-btn vp-btn-secondary"
						onclick={() => openUpdateReview(inspectingPlugin.id)}
					>
						<ArrowUpCircle size={14} />
						{t('plugins.updateTo', { version: inspectingPlugin.latestVersion })}
					</button>
				{/if}
				<button
					type="button"
					class="vp-btn vp-btn-danger"
					onclick={() => handleUninstallConfirm(inspectingPlugin.id)}
				>
					<Trash2 size={14} />
					{t('plugins.uninstall')}
				</button>
				{#if inspectingPlugin.enabled}
					<a
						href="/plugins/{inspectingPlugin.id}"
						class="vp-btn vp-btn-primary"
						onclick={() => (inspectingId = null)}
					>
						<PackageCheck size={14} />
						{t('plugins.openWorkspace')}
					</a>
				{/if}
			{/if}
		{/if}
	{/snippet}
</Modal>

<!-- Native <dialog> Modal: Enterprise Atomic Update Review & Permission Diff Guard -->
<Modal
	open={reviewingUpdatePlugin !== null}
	title={reviewingUpdatePlugin ? `Review Update — ${reviewingUpdatePlugin.name}` : 'Review Update'}
	subtitle={reviewingUpdatePlugin
		? `Atomic .vpkg upgrade: v${reviewingUpdatePlugin.version} → v${reviewingUpdatePlugin.latestVersion} (SDK API v${reviewingUpdatePlugin.pendingUpdate?.sdkApi ?? reviewingUpdatePlugin.sdkApi ?? 1})`
		: undefined}
	size="lg"
	onclose={() => (reviewingUpdateId = null)}
>
	{#if reviewingUpdatePlugin}
		<div class="space-y-4">
			<!-- Package Breakdown: Backend Binary + Frontend ES Module -->
			<div class="grid grid-cols-1 gap-3 sm:grid-cols-3">
				<div class="vp-card-subtle p-3">
					<p class="text-[11px]" style="color: var(--text-muted);">Backend Adapter</p>
					<p class="mt-0.5 font-mono text-xs font-semibold">
						{reviewingUpdatePlugin.pendingUpdate?.backendBinary ?? `bin/vpanel-${reviewingUpdatePlugin.id}d`}
					</p>
					<p class="mt-0.5 font-mono text-[10px]" style="color: var(--text-muted);">
						{reviewingUpdatePlugin.pendingUpdate?.downloadSizeMb ?? reviewingUpdatePlugin.downloadSizeMb} MB (.tar.zst)
					</p>
				</div>
				<div class="vp-card-subtle p-3">
					<p class="text-[11px]" style="color: var(--text-muted);">Frontend UI Bundle</p>
					<p class="mt-0.5 font-mono text-xs font-semibold">
						ui/entry.js ({reviewingUpdatePlugin.pendingUpdate?.uiBundleKb ?? reviewingUpdatePlugin.uiBundleKb ?? 40} KB)
					</p>
					<p class="mt-0.5 text-[10px]" style="color: var(--text-muted);">
						Hot-swapped ES Module
					</p>
				</div>
				<div class="vp-card-subtle p-3">
					<p class="text-[11px]" style="color: var(--text-muted);">Integrity &amp; Safety</p>
					<p class="mt-0.5 inline-flex items-center gap-1 font-mono text-xs font-semibold" style="color: var(--ok);">
						<CheckCircle2 size={13} /> Ed25519 + SHA-256
					</p>
					<p class="mt-0.5 font-mono text-[10px]" style="color: var(--text-muted);">
						Auto-rollback enabled
					</p>
				</div>
			</div>

			<!-- Changelog -->
			<div class="space-y-2">
				<h3 class="text-xs font-semibold tracking-wider uppercase" style="color: var(--text-secondary);">
					What’s New in v{reviewingUpdatePlugin.latestVersion}
				</h3>
				<ul class="vp-card-subtle list-disc space-y-1.5 py-3 pr-4 pl-7 text-xs" style="color: var(--text-secondary);">
					{#each reviewingUpdatePlugin.pendingUpdate?.changelog ?? ['Security hardening & compatibility improvements for vPanel plugin SDK.'] as item (item)}
						<li>{item}</li>
					{/each}
				</ul>
			</div>

			<!-- Permission Diff Guard -->
			{#if updateHasNewPerms && reviewingUpdatePlugin.pendingUpdate?.addedPermissions}
				<div
					class="rounded-xl border p-4 space-y-3"
					style="background: var(--warn-soft); border-color: color-mix(in srgb, var(--warn) 40%, transparent);"
				>
					<div class="flex items-start gap-2.5">
						<ShieldAlert size={16} class="mt-0.5 shrink-0" style="color: var(--warn);" />
						<div class="space-y-1">
							<p class="text-xs font-semibold" style="color: var(--text-primary);">
								Permission Diff Detected — Explicit Approval Required
							</p>
							<p class="text-[11px]" style="color: var(--text-secondary);">
								v{reviewingUpdatePlugin.latestVersion} requests additional host permissions compared to v{reviewingUpdatePlugin.version}:
							</p>
						</div>
					</div>

					<div class="space-y-1.5 rounded-lg p-3 font-mono text-xs" style="background: var(--bg-surface);">
						{#if (reviewingUpdatePlugin.pendingUpdate.addedPermissions.filesystem?.length ?? 0) > 0}
							<div>
								<span style="color: var(--warn);">+ Filesystem:</span>
								{reviewingUpdatePlugin.pendingUpdate.addedPermissions.filesystem?.join(', ')}
							</div>
						{/if}
						{#if (reviewingUpdatePlugin.pendingUpdate.addedPermissions.networkPorts?.length ?? 0) > 0}
							<div>
								<span style="color: var(--warn);">+ Network Ports:</span>
								{reviewingUpdatePlugin.pendingUpdate.addedPermissions.networkPorts?.join(', ')}
							</div>
						{/if}
						{#if (reviewingUpdatePlugin.pendingUpdate.addedPermissions.systemdUnits?.length ?? 0) > 0}
							<div>
								<span style="color: var(--warn);">+ Systemd Units:</span>
								{reviewingUpdatePlugin.pendingUpdate.addedPermissions.systemdUnits?.join(', ')}
							</div>
						{/if}
					</div>

					<label class="flex items-center gap-2 text-xs font-medium cursor-pointer">
						<input
							type="checkbox"
							class="size-4 accent-indigo-500"
							bind:checked={approvedPermDiff}
						/>
						<span>I have reviewed and approve these newly requested permissions</span>
					</label>
				</div>
			{:else}
				<div
					class="rounded-xl border px-4 py-3 flex items-center gap-2.5 text-xs"
					style="background: var(--bg-surface-subtle); border-color: var(--border-subtle);"
				>
					<ShieldCheck size={16} class="shrink-0" style="color: var(--ok);" />
					<span>
						<strong>No new permissions requested</strong> — identical host permissions as v{reviewingUpdatePlugin.version}.
					</span>
				</div>
			{/if}

			<!-- OS Package Isolation Notice -->
			<div
				class="rounded-xl border px-4 py-3 flex items-start gap-2.5 text-[11px]"
				style="background: var(--bg-surface-subtle); border-color: var(--border-subtle); color: var(--text-secondary);"
			>
				<Info size={14} class="mt-0.5 shrink-0" style="color: var(--accent);" />
				<p>
					<strong>OS Package Isolation:</strong> This atomic update upgrades only the vPanel plugin adapter &amp; UI bundle (<code class="font-mono">.vpkg</code>). Underlying OS packages (<code class="font-mono">{reviewingUpdatePlugin.permissions.osPackages.join(', ')}</code>) are never silently upgraded to avoid service breaking changes. Previous release <code class="font-mono">v{reviewingUpdatePlugin.version}</code> is retained for 1-click rollback.
				</p>
			</div>
		</div>
	{/if}

	{#snippet footer()}
		<button type="button" class="vp-btn vp-btn-secondary" onclick={() => (reviewingUpdateId = null)}>
			{t('common.cancel')}
		</button>
		<button
			type="button"
			class="vp-btn vp-btn-primary"
			disabled={updateHasNewPerms && !approvedPermDiff}
			onclick={confirmAtomicUpdate}
		>
			<ArrowUpCircle size={14} />
			{updateHasNewPerms ? 'Approve Permissions & Update' : 'Run Atomic Update'}
		</button>
	{/snippet}
</Modal>
