<script lang="ts">
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import Badge from '#lib/components/ui/Badge.svelte';
	import PluginIcon from '#lib/components/ui/PluginIcon.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import {
		ArrowLeft,
		Download,
		Plus,
		Power,
		ShieldCheck,
		SlidersHorizontal,
		Trash2
	} from '@lucide/svelte';

	const pluginId = $derived(page.params.id ?? '');
	const plugin = $derived(panelStore.getPlugin(pluginId));
	let newItemValue = $state('');

	function handleAddItem(e: SubmitEvent) {
		e.preventDefault();
		if (!plugin || !newItemValue.trim()) return;
		panelStore.addPluginResourceRow(plugin.id, newItemValue);
		newItemValue = '';
	}

	async function handleUninstall() {
		if (!plugin) return;
		await panelStore.uninstallPlugin(plugin.id);
		await goto('/plugins');
	}
</script>

{#if !plugin}
	<div class="vp-card flex flex-col items-center justify-center p-12 text-center">
		<h2 class="text-base font-semibold">Plugin tidak ditemukan</h2>
		<p class="mt-1 text-xs" style="color: var(--text-secondary);">
			ID plugin <code class="font-mono">{pluginId}</code> tidak ada di registry.
		</p>
		<a href="/plugins" class="vp-btn vp-btn-primary mt-4">
			<ArrowLeft size={14} />
			Kembali ke Plugin Store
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
		<h2 class="mt-4 text-base font-semibold">{plugin.name} belum terpasang</h2>
		<p class="mt-1 max-w-md text-xs" style="color: var(--text-secondary);">
			Fitur ini tidak dibundel dalam core vPanel agar server tetap ringan. Unduh plugin ({plugin.downloadSizeMb} MB) untuk membuka workspace ini.
		</p>
		<div class="mt-5 flex items-center gap-2">
			<a href="/plugins" class="vp-btn vp-btn-secondary">Kembali</a>
			<button
				type="button"
				class="vp-btn vp-btn-primary"
				onclick={() => void panelStore.installPlugin(plugin.id)}
			>
				<Download size={14} />
				Install Sekarang ({plugin.downloadSizeMb} MB)
			</button>
		</div>
	</div>
{:else if !plugin.enabled}
	<div class="vp-card flex flex-col items-center justify-center p-12 text-center">
		<h2 class="text-base font-semibold">{plugin.name} sedang dinonaktifkan</h2>
		<p class="mt-1 max-w-md text-xs" style="color: var(--text-secondary);">
			Service plugin berhenti dan tidak memakan RAM. Aktifkan kembali untuk mengelola {plugin.shortName}.
		</p>
		<div class="mt-5 flex items-center gap-2">
			<a href="/plugins" class="vp-btn vp-btn-secondary">Plugin Store</a>
			<button
				type="button"
				class="vp-btn vp-btn-primary"
				onclick={() => panelStore.togglePluginEnabled(plugin.id)}
			>
				<Power size={14} />
				Aktifkan Plugin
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
							<Badge tone="ok" dot>Plugin Aktif</Badge>
							<span class="font-mono text-xs" style="color: var(--text-muted);">
								v{plugin.version}
							</span>
						</div>
						<p class="mt-1 text-xs" style="color: var(--text-secondary);">{plugin.tagline}</p>
						<div class="mt-2 flex flex-wrap items-center gap-3 font-mono text-[11px]" style="color: var(--text-muted);">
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
						onclick={() => panelStore.togglePluginEnabled(plugin.id)}
					>
						<Power size={14} />
						Nonaktifkan
					</button>
					<button type="button" class="vp-btn vp-btn-danger" onclick={() => void handleUninstall()}>
						<Trash2 size={14} />
						Uninstall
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
				<form onsubmit={handleAddItem} class="flex items-center gap-2">
					<input
						type="text"
						bind:value={newItemValue}
						placeholder={plugin.workspace.addPlaceholder}
						aria-label={plugin.workspace.addLabel}
						class="vp-input w-56 font-mono text-xs"
					/>
					<button type="submit" class="vp-btn vp-btn-primary">
						<Plus size={14} />
						{plugin.workspace.addLabel}
					</button>
				</form>
			</div>

			<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
			<div tabindex="0" role="region" aria-label={plugin.workspace.resourceTitle} class="vp-table-wrapper">
				<table class="vp-table">
					<thead>
						<tr>
							{#each plugin.workspace.columns as col (col.key)}
								<th>{col.label}</th>
							{/each}
							<th>Status</th>
							<th class="text-right">Aksi</th>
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
										<td class={['text-xs', col.mono && 'font-mono']} style="color: var(--text-secondary);">
											{row.values[col.key] ?? '-'}
										</td>
									{/if}
								{/each}
								<td>
									<Badge tone={row.status === 'active' ? 'ok' : row.status === 'warning' ? 'warn' : 'neutral'} dot>
										{row.status}
									</Badge>
								</td>
								<td>
									<div class="flex justify-end">
										<button
											type="button"
											class="vp-btn vp-btn-ghost p-1.5"
											style="color: var(--danger);"
											aria-label="Hapus item"
											onclick={() => panelStore.removePluginResourceRow(plugin.id, row.id)}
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
				<h3 class="text-sm font-semibold">Konfigurasi Plugin ({plugin.id})</h3>
			</div>
			<div class="mt-3 divide-y" style="border-color: var(--border-subtle);">
				{#each plugin.workspace.quickConfig as cfg (cfg.key)}
					<div class="flex flex-col justify-between gap-2 py-3 first:pt-1 last:pb-0 sm:flex-row sm:items-center">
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
{/if}
