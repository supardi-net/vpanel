<script lang="ts">
	import type { SystemService } from '#lib/api/types';
	import Badge from '#lib/components/ui/Badge.svelte';
	import Modal from '#lib/components/ui/Modal.svelte';
	import { t } from '#lib/i18n/index.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { FileText, Play, RotateCw, Search, Square } from '@lucide/svelte';

	let search = $state('');
	let filter = $state<'all' | 'active' | 'inactive' | 'plugin'>('all');
	let viewingServiceName = $state<string | null>(null);

	const viewingService = $derived<SystemService | null>(
		viewingServiceName ? panelStore.services.find((s) => s.name === viewingServiceName) ?? null : null
	);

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
										onclick={() => panelStore.controlService(svc.name, 'stop')}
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
									onclick={() => (viewingServiceName = svc.name)}
								>
									<FileText size={14} />
								</button>
							</div>
						</td>
					</tr>
				{/each}
			</tbody>
		</table>
	</div>
</div>

<Modal
	open={viewingService !== null}
	title={viewingService ? t('services.logsTitle', { name: viewingService.name }) : ''}
	subtitle={viewingService?.description}
	size="lg"
	onclose={() => (viewingServiceName = null)}
>
	{#if viewingService}
		<div
			class="rounded-lg border p-4 font-mono text-xs leading-relaxed"
			style="background: var(--bg-terminal); color: #e4e4e7; border-color: #27272a; color-scheme: dark;"
		>
			{#each viewingService.logs as line, idx (idx)}
				<div class="py-0.5">{line}</div>
			{/each}
		</div>
	{/if}

	{#snippet footer()}
		<button type="button" class="vp-btn vp-btn-primary" onclick={() => (viewingServiceName = null)}>
			{t('common.close')}
		</button>
	{/snippet}
</Modal>
