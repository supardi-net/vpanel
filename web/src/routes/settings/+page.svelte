<script lang="ts">
	import Badge from '#lib/components/ui/Badge.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { themeStore, type ThemePreference } from '#lib/stores/theme.svelte';
	import { Monitor, Moon, RotateCcw, Save, Sun } from '@lucide/svelte';

	let hostname = $state(panelStore.settings.hostname);
	let timezone = $state(panelStore.settings.timezone);
	let panelPort = $state(panelStore.settings.panelPort);
	let registryUrl = $state(panelStore.settings.registryUrl);
	let registryChannel = $state(panelStore.settings.registryChannel);
	let autoVerifySignatures = $state(panelStore.settings.autoVerifySignatures);
	let autoCleanPluginCache = $state(panelStore.settings.autoCleanPluginCache);

	function handleSave(e: SubmitEvent) {
		e.preventDefault();
		panelStore.updateSettings({
			hostname: hostname.trim() || panelStore.settings.hostname,
			timezone,
			panelPort: Number(panelPort) || 8443,
			registryUrl: registryUrl.trim(),
			registryChannel,
			autoVerifySignatures,
			autoCleanPluginCache
		});
	}

	const themeOptions: Array<{
		id: ThemePreference;
		label: string;
		desc: string;
		icon: typeof Monitor;
	}> = [
		{
			id: 'system',
			label: 'System',
			desc: `Ikuti preferensi OS (Saat ini ${themeStore.systemScheme === 'dark' ? 'gelap' : 'terang'})`,
			icon: Monitor
		},
		{
			id: 'light',
			label: 'Light',
			desc: 'Tampilan terang bersih sepanjang waktu',
			icon: Sun
		},
		{
			id: 'dark',
			label: 'Dark',
			desc: 'Tampilan gelap kontras nyaman untuk kerja lama',
			icon: Moon
		}
	];
</script>

<div class="max-w-3xl space-y-6">
	<div>
		<h2 class="text-lg font-semibold tracking-tight">System & Panel Settings</h2>
		<p class="mt-0.5 text-xs" style="color: var(--text-secondary);">
			Konfigurasi tampilan WebUI, identitas host, serta sumber registry untuk mengunduh plugin.
		</p>
	</div>

	<!-- Appearance 3-State Control (Modern Web Guidance) -->
	<section class="vp-card p-5">
		<h3 class="text-sm font-semibold">Tampilan & Tema (Color Scheme)</h3>
		<p class="mt-1 text-xs" style="color: var(--text-secondary);">
			Pilih apakah WebUI mengikuti tema sistem operasi atau dikunci ke Light/Dark.
		</p>

		<div class="mt-4 grid grid-cols-1 gap-3 sm:grid-cols-3" role="radiogroup" aria-label="Pilih tema warna">
			{#each themeOptions as opt (opt.id)}
				<button
					type="button"
					role="radio"
					aria-checked={themeStore.preference === opt.id}
					onclick={() => themeStore.setPreference(opt.id)}
					class="flex flex-col items-start gap-2 rounded-xl border p-3.5 text-left transition-colors"
					style={themeStore.preference === opt.id
						? 'background: var(--accent-soft); border-color: var(--accent);'
						: 'background: var(--bg-surface-subtle); border-color: var(--border-subtle);'}
				>
					<div class="flex w-full items-center justify-between">
						<opt.icon
							size={16}
							style={themeStore.preference === opt.id ? 'color: var(--accent);' : 'color: var(--text-secondary);'}
						/>
						{#if themeStore.preference === opt.id}
							<Badge tone="accent">Aktif</Badge>
						{/if}
					</div>
					<div>
						<p class="text-sm font-semibold">{opt.label}</p>
						<p class="mt-0.5 text-[11px] leading-snug" style="color: var(--text-secondary);">
							{opt.id === 'system'
								? `Ikuti OS (Saat ini ${themeStore.systemScheme === 'dark' ? 'gelap' : 'terang'})`
								: opt.desc}
						</p>
					</div>
				</button>
			{/each}
		</div>
	</section>

	<!-- Server & Plugin Registry Form -->
	<form onsubmit={handleSave} class="vp-card space-y-5 p-5">
		<div>
			<h3 class="text-sm font-semibold">Host & Plugin Registry</h3>
			<p class="mt-1 text-xs" style="color: var(--text-secondary);">
				Pengaturan dasar daemon <code class="font-mono">vpaneld</code> dan kanal rilis plugin.
			</p>
		</div>

		<div class="grid grid-cols-1 gap-4 sm:grid-cols-2">
			<label class="block space-y-1.5 text-xs font-medium">
				<span>Server Hostname</span>
				<input type="text" bind:value={hostname} class="vp-input w-full font-mono" />
			</label>
			<label class="block space-y-1.5 text-xs font-medium">
				<span>Timezone</span>
				<select bind:value={timezone} class="vp-input w-full">
					<option value="Asia/Jakarta">Asia/Jakarta (WIB, UTC+7)</option>
					<option value="Asia/Makassar">Asia/Makassar (WITA, UTC+8)</option>
					<option value="Asia/Singapore">Asia/Singapore (UTC+8)</option>
					<option value="UTC">UTC</option>
				</select>
			</label>
		</div>

		<div class="grid grid-cols-1 gap-4 sm:grid-cols-3">
			<label class="block space-y-1.5 text-xs font-medium sm:col-span-2">
				<span>Plugin Registry Index URL</span>
				<input type="url" bind:value={registryUrl} class="vp-input w-full font-mono text-xs" />
			</label>
			<label class="block space-y-1.5 text-xs font-medium">
				<span>Release Channel</span>
				<select bind:value={registryChannel} class="vp-input w-full">
					<option value="stable">Stable</option>
					<option value="beta">Beta</option>
				</select>
			</label>
		</div>

		<label class="block max-w-[12rem] space-y-1.5 text-xs font-medium">
			<span>Panel HTTPS Port</span>
			<input type="number" min="1024" max="65535" bind:value={panelPort} class="vp-input w-full font-mono" />
		</label>

		<div class="space-y-2.5 border-t pt-4" style="border-color: var(--border-subtle);">
			<label class="flex items-start gap-2.5 text-xs">
				<input type="checkbox" bind:checked={autoVerifySignatures} class="mt-0.5 size-4 accent-indigo-500" />
				<span>
					<strong class="block font-medium">Wajibkan Verifikasi Tanda Tangan Ed25519</strong>
					<span style="color: var(--text-secondary);">
						Tolak paket plugin (.vpkg) jika checksum SHA-256 atau signature publisher tidak valid.
					</span>
				</span>
			</label>

			<label class="flex items-start gap-2.5 text-xs">
				<input type="checkbox" bind:checked={autoCleanPluginCache} class="mt-0.5 size-4 accent-indigo-500" />
				<span>
					<strong class="block font-medium">Bersihkan Arsip Cache Otomatis Setelah Install</strong>
					<span style="color: var(--text-secondary);">
						Hapus file unduhan sementara agar disk VPS tetap hemat.
					</span>
				</span>
			</label>
		</div>

		<div class="flex justify-end pt-2">
			<button type="submit" class="vp-btn vp-btn-primary">
				<Save size={14} />
				Simpan Pengaturan
			</button>
		</div>
	</form>

	<!-- Phase 1 Mock API Reset Zone -->
	<section class="vp-card flex flex-col justify-between gap-4 p-5 sm:flex-row sm:items-center">
		<div>
			<div class="flex items-center gap-2">
				<h3 class="text-sm font-semibold">Reset Mock API State</h3>
				<Badge tone="info">Phase 1 WebUI Mode</Badge>
			</div>
			<p class="mt-1 text-xs" style="color: var(--text-secondary);">
				Kembalikan daftar plugin terpasang, firewall, cron, dan file mock ke kondisi awal.
			</p>
		</div>
		<button
			type="button"
			class="vp-btn vp-btn-danger shrink-0 self-start sm:self-auto"
			onclick={() => panelStore.resetDemoState()}
		>
			<RotateCcw size={14} />
			Reset Demo
		</button>
	</section>
</div>
