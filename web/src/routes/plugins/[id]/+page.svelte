<script lang="ts">
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import type { PluginFormField } from '#lib/api/types';
	import Badge from '#lib/components/ui/Badge.svelte';
	import Modal from '#lib/components/ui/Modal.svelte';
	import PluginIcon from '#lib/components/ui/PluginIcon.svelte';
	import { t } from '#lib/i18n/index.svelte';
	import { confirmStore } from '#lib/stores/confirm.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import {
		ArrowLeft,
		Download,
		Plus,
		Power,
		RotateCw,
		ShieldCheck,
		SlidersHorizontal,
		Trash2
	} from '@lucide/svelte';

	const pluginId = $derived(page.params.id ?? '');
	const plugin = $derived(panelStore.getPlugin(pluginId));

	let addModalOpen = $state(false);
	let formValues = $state<Record<string, string>>({});

	const activeFields = $derived.by<PluginFormField[]>(() => {
		if (!plugin) return [];
		if (plugin.workspace.addFormFields && plugin.workspace.addFormFields.length > 0) {
			return plugin.workspace.addFormFields;
		}
		return [
			{
				key: plugin.workspace.addFieldKey,
				label: plugin.workspace.addLabel,
				placeholder: plugin.workspace.addPlaceholder,
				required: true,
				mono: true
			}
		];
	});

	function openAddModal() {
		const initial: Record<string, string> = {};
		for (const field of activeFields) {
			initial[field.key] = field.defaultValue ?? field.options?.[0] ?? '';
		}
		formValues = initial;
		addModalOpen = true;
	}

	function handleAddSubmit(e: SubmitEvent) {
		e.preventDefault();
		if (!plugin) return;
		const primary = (formValues[plugin.workspace.addFieldKey] ?? '').trim();
		if (!primary) return;
		panelStore.addPluginResourceRow(plugin.id, formValues);
		addModalOpen = false;
	}

	async function handleUninstall() {
		if (!plugin) return;
		const ok = await confirmStore.ask({
			title: `Uninstall ${plugin.name}?`,
			description:
				'Stops the plugin sidecar daemon and removes the .vpkg package from this server node.',
			target: `${plugin.name} (v${plugin.version})`,
			consequence:
				'Plugin management endpoints and workers will stop immediately.',
			confirmLabel: 'Hold to Uninstall',
			mode: 'hold'
		});
		if (!ok) return;
		await panelStore.uninstallPlugin(plugin.id);
		await goto('/plugins');
	}
</script>

{#if !plugin}
	<div class="vp-card flex flex-col items-center justify-center p-12 text-center">
		<h2 class="text-base font-semibold">{t('workspace.notFoundTitle')}</h2>
		<p class="mt-1 text-xs" style="color: var(--text-secondary);">
			{t('workspace.notFoundDesc', { id: pluginId })}
		</p>
		<a href="/plugins" class="vp-btn vp-btn-primary mt-4">
			<ArrowLeft size={14} />
			{t('workspace.backToStore')}
		</a>
	</div>
{:else if plugin.status !== 'installed'}
	<div class="vp-card flex flex-col items-center justify-center p-12 text-center">
		<div
			class="flex size-12 items-center justify-center rounded-2xl border"
			style="background: var(--bg-surface-subtle); border-color: var(--border-subtle); color: var(--accent);"
		>
			<PluginIcon icon={plugin.icon} size={24} />
		</div>
		<h2 class="mt-4 text-base font-semibold">
			{t('workspace.notInstalledTitle', { name: plugin.name })}
		</h2>
		<p class="mt-1 max-w-md text-xs" style="color: var(--text-secondary);">
			{t('workspace.notInstalledDesc', { mb: plugin.downloadSizeMb })}
		</p>
		<div class="mt-5 flex items-center gap-2">
			<a href="/plugins" class="vp-btn vp-btn-secondary">{t('workspace.backToStore')}</a>
			<button
				type="button"
				class="vp-btn vp-btn-primary"
				onclick={() => void panelStore.installPlugin(plugin.id)}
			>
				<Download size={14} />
				{t('workspace.installNow', { mb: plugin.downloadSizeMb })}
			</button>
		</div>
	</div>
{:else if !plugin.enabled}
	<div class="vp-card flex flex-col items-center justify-center p-12 text-center">
		<h2 class="text-base font-semibold">
			{t('workspace.disabledTitle', { name: plugin.name })}
		</h2>
		<p class="mt-1 max-w-md text-xs" style="color: var(--text-secondary);">
			{t('workspace.disabledDesc', { shortName: plugin.shortName })}
		</p>
		<div class="mt-5 flex items-center gap-2">
			<a href="/plugins" class="vp-btn vp-btn-secondary">{t('nav.pluginStore')}</a>
			<button
				type="button"
				class="vp-btn vp-btn-primary"
				onclick={() => panelStore.togglePluginEnabled(plugin.id)}
			>
				<Power size={14} />
				{t('workspace.enablePlugin')}
			</button>
		</div>
	</div>
{:else}
	<div class="space-y-6">
		<!-- Plugin Header -->
		<section class="vp-card p-5">
			<div class="flex flex-col justify-between gap-4 lg:flex-row lg:items-center">
				<div class="flex items-start gap-3.5">
					<div
						class="flex size-11 shrink-0 items-center justify-center rounded-xl border"
						style="background: var(--accent-soft); border-color: var(--accent-border); color: var(--accent);"
					>
						<PluginIcon icon={plugin.icon} size={22} />
					</div>
					<div>
						<div class="flex flex-wrap items-center gap-2">
							<h2 class="text-lg font-semibold tracking-tight">{plugin.name}</h2>
							<Badge tone="ok" dot>{t('workspace.activeBadge')}</Badge>
							<span class="font-mono text-xs" style="color: var(--text-muted);">
								v{plugin.version}
							</span>
						</div>
						<p class="mt-1 text-xs" style="color: var(--text-secondary);">{plugin.tagline}</p>
						<div
							class="mt-2 flex flex-wrap items-center gap-3 font-mono text-[11px]"
							style="color: var(--text-muted);"
						>
							<span class="inline-flex items-center gap-1">
								<ShieldCheck size={12} style="color: var(--ok);" />
								IPC: /run/vpanel/plugins/{plugin.id}.sock
							</span>
							<span>Disk: {plugin.installedSizeMb} MB</span>
							<span>RAM: ~{plugin.memoryFootprintMb} MB</span>
						</div>
					</div>
				</div>

				<div class="flex flex-wrap items-center gap-2">
					<button
						type="button"
						class="vp-btn vp-btn-secondary"
						disabled={panelStore.restartingPluginId === plugin.id}
						onclick={() => void panelStore.restartPlugin(plugin.id)}
					>
						<RotateCw
							size={14}
							class={panelStore.restartingPluginId === plugin.id ? 'animate-spin' : ''}
						/>
						{panelStore.restartingPluginId === plugin.id
							? t('plugins.restarting')
							: t('plugins.restart')}
					</button>
					<button
						type="button"
						class="vp-btn vp-btn-secondary"
						onclick={() => panelStore.togglePluginEnabled(plugin.id)}
					>
						<Power size={14} />
						{t('plugins.disable')}
					</button>
					<button type="button" class="vp-btn vp-btn-danger" onclick={() => void handleUninstall()}>
						<Trash2 size={14} />
						{t('plugins.uninstall')}
					</button>
				</div>
			</div>
		</section>

		<!-- Plugin Summary Metrics -->
		<section class="grid grid-cols-2 gap-4 lg:grid-cols-4">
			{#each plugin.workspace.summaryStats as stat (stat.label)}
				<div class="vp-card p-4">
					<p class="text-xs" style="color: var(--text-secondary);">{stat.label}</p>
					<p class="mt-1 font-mono text-xl font-semibold">{stat.value}</p>
					<p class="mt-1 text-[11px]" style="color: var(--text-muted);">{stat.hint}</p>
				</div>
			{/each}
		</section>

		<!-- Main Resource Workspace Table -->
		<section class="space-y-3">
			<div class="flex flex-col justify-between gap-3 sm:flex-row sm:items-center">
				<h3 class="text-sm font-semibold">{plugin.workspace.resourceTitle}</h3>
				<button
					type="button"
					class="vp-btn vp-btn-primary self-start sm:self-auto"
					onclick={openAddModal}
				>
					<Plus size={14} />
					{plugin.workspace.addLabel}
				</button>
			</div>

			<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
			<div
				tabindex="0"
				role="region"
				aria-label={plugin.workspace.resourceTitle}
				class="vp-table-wrapper"
			>
				<table class="vp-table">
					<thead>
						<tr>
							{#each plugin.workspace.columns as col (col.key)}
								<th>{col.label}</th>
							{/each}
							<th>{t('common.status')}</th>
							<th class="text-right">{t('common.actions')}</th>
						</tr>
					</thead>
					<tbody>
						{#each plugin.workspace.rows as row (row.id)}
							<tr>
								{#each plugin.workspace.columns as col, idx (col.key)}
									{#if idx === 0}
										<th scope="row" class={['text-xs', col.mono && 'font-mono']}>
											{row.values[col.key] ?? '-'}
										</th>
									{:else}
										<td
											class={['text-xs', col.mono && 'font-mono']}
											style="color: var(--text-secondary);"
										>
											{row.values[col.key] ?? '-'}
										</td>
									{/if}
								{/each}
								<td>
									<Badge
										tone={row.status === 'active'
											? 'ok'
											: row.status === 'warning'
												? 'warn'
												: 'neutral'}
										dot
									>
										{row.status}
									</Badge>
								</td>
								<td>
									<div class="flex justify-end">
										<button
											type="button"
											class="vp-btn vp-btn-ghost p-1.5"
											style="color: var(--danger);"
											aria-label={t('common.delete')}
											onclick={async () => {
												const ok = await confirmStore.ask({
													title: 'Delete Resource Entry?',
													description: `Removes this resource from ${plugin.name}.`,
													target: row.values[plugin.workspace.columns[0]?.key] ?? row.id,
													confirmLabel: 'Delete Entry'
												});
												if (ok) panelStore.removePluginResourceRow(plugin.id, row.id);
											}}
										>
											<Trash2 size={14} />
										</button>
									</div>
								</td>
							</tr>
						{/each}
					</tbody>
				</table>
			</div>
		</section>

		<!-- Plugin Quick Config -->
		<section class="vp-card p-5">
			<div class="flex items-center gap-2">
				<SlidersHorizontal size={15} style="color: var(--accent);" />
				<h3 class="text-sm font-semibold">{t('workspace.configHeading', { id: plugin.id })}</h3>
			</div>
			<div class="mt-3 divide-y" style="border-color: var(--border-subtle);">
				{#each plugin.workspace.quickConfig as cfg (cfg.key)}
					<div
						class="flex flex-col justify-between gap-2 py-3 first:pt-1 last:pb-0 sm:flex-row sm:items-center"
					>
						<div>
							<p class="text-sm font-medium">{cfg.label}</p>
							<p class="text-xs" style="color: var(--text-secondary);">{cfg.description}</p>
						</div>
						<span
							class="self-start rounded-md px-2.5 py-1 font-mono text-xs font-medium sm:self-auto"
							style="background: var(--bg-surface-subtle); color: var(--text-primary);"
						>
							{cfg.value}
						</span>
					</div>
				{/each}
			</div>
		</section>
	</div>

	<!-- Schema-Driven Native <dialog> Modal for Adding Plugin Resources -->
	<Modal
		open={addModalOpen}
		title={plugin.workspace.addLabel}
		subtitle="{plugin.name} · {panelStore.system.hostname}"
		onclose={() => (addModalOpen = false)}
	>
		<form id="plugin-resource-form" onsubmit={handleAddSubmit} class="space-y-3.5">
			{#each activeFields as field, idx (field.key)}
				<label class="block space-y-1.5 text-xs font-medium">
					<span>{field.label}</span>
					{#if field.type === 'select' && field.options}
						<select
							bind:value={formValues[field.key]}
							class={['vp-input w-full', field.mono && 'font-mono']}
						>
							{#each field.options as opt (opt)}
								<option value={opt}>{opt}</option>
							{/each}
						</select>
					{:else if idx === 0}
						<!-- svelte-ignore a11y_autofocus -->
						<input
							type={field.type ?? 'text'}
							required={field.required}
							autofocus
							bind:value={formValues[field.key]}
							placeholder={field.placeholder}
							class={['vp-input w-full', field.mono && 'font-mono']}
						/>
					{:else}
						<input
							type={field.type ?? 'text'}
							required={field.required}
							bind:value={formValues[field.key]}
							placeholder={field.placeholder}
							class={['vp-input w-full', field.mono && 'font-mono']}
						/>
					{/if}
				</label>
			{/each}
		</form>

		{#snippet footer()}
			<button
				type="button"
				class="vp-btn vp-btn-secondary"
				onclick={() => (addModalOpen = false)}
			>
				{t('common.cancel')}
			</button>
			<button type="submit" form="plugin-resource-form" class="vp-btn vp-btn-primary">
				<Plus size={14} />
				{plugin.workspace.addLabel}
			</button>
		{/snippet}
	</Modal>
{/if}
