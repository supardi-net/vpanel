<script lang="ts">
	import Badge from '#lib/components/ui/Badge.svelte';
	import Modal from '#lib/components/ui/Modal.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { Play, Plus, Power, Trash2 } from '@lucide/svelte';

	let addOpen = $state(false);
	let name = $state('');
	let schedule = $state('0 2 * * *');
	let humanSchedule = $state('Setiap hari pukul 02:00');
	let command = $state('');
	let user = $state('root');

	const presets = [
		{ expr: '*/5 * * * *', label: 'Tiap 5 menit' },
		{ expr: '0 * * * *', label: 'Setiap jam' },
		{ expr: '0 2 * * *', label: 'Harian 02:00' },
		{ expr: '0 6 * * 1', label: 'Senin 06:00' }
	];

	function handleAdd(e: SubmitEvent) {
		e.preventDefault();
		if (!name.trim() || !schedule.trim() || !command.trim()) return;
		panelStore.addCronJob({
			name: name.trim(),
			schedule: schedule.trim(),
			humanSchedule: humanSchedule.trim() || schedule.trim(),
			command: command.trim(),
			user,
			enabled: true
		});
		name = '';
		command = '';
		addOpen = false;
	}
</script>

<div class="space-y-5">
	<div class="flex flex-col justify-between gap-3 sm:flex-row sm:items-center">
		<div>
			<h2 class="text-lg font-semibold tracking-tight">Cron Jobs</h2>
			<p class="mt-0.5 text-xs" style="color: var(--text-secondary);">
				Jadwalkan script pemeliharaan rutin sistem tanpa perlu mengedit <code class="font-mono">crontab</code> secara manual.
			</p>
		</div>

		<button type="button" class="vp-btn vp-btn-primary self-start" onclick={() => (addOpen = true)}>
			<Plus size={15} />
			Tambah Cron Job
		</button>
	</div>

	<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
	<div tabindex="0" role="region" aria-label="Daftar cron jobs" class="vp-table-wrapper">
		<table class="vp-table">
			<thead>
				<tr>
					<th>Tugas & Perintah</th>
					<th>Jadwal</th>
					<th>User</th>
					<th>Status Terakhir</th>
					<th class="text-right">Aksi</th>
				</tr>
			</thead>
			<tbody>
				{#each panelStore.cronJobs as job (job.id)}
					<tr>
						<th scope="row">
							<div class="space-y-1">
								<div class="flex items-center gap-2">
									<span class="text-sm font-medium">{job.name}</span>
									{#if !job.enabled}
										<Badge tone="neutral">Nonaktif</Badge>
									{/if}
								</div>
								<code
									class="block max-w-md truncate rounded px-2 py-0.5 font-mono text-[11px]"
									style="background: var(--bg-surface-subtle); color: var(--text-secondary);"
								>
									{job.command}
								</code>
							</div>
						</th>
						<td>
							<div class="font-mono text-xs font-semibold">{job.schedule}</div>
							<div class="text-xs" style="color: var(--text-muted);">{job.humanSchedule}</div>
						</td>
						<td class="font-mono text-xs" style="color: var(--text-secondary);">{job.user}</td>
						<td>
							<div class="space-y-1">
								{#if job.lastStatus === 'success'}
									<Badge tone="ok" dot>Sukses</Badge>
								{:else if job.lastStatus === 'failed'}
									<Badge tone="danger" dot>Gagal</Badge>
								{:else}
									<Badge tone="neutral">Belum jalan</Badge>
								{/if}
								<div class="text-[11px]" style="color: var(--text-muted);">{job.lastRun}</div>
							</div>
						</td>
						<td>
							<div class="flex items-center justify-end gap-1">
								<button
									type="button"
									class="vp-btn vp-btn-secondary px-2.5 py-1 text-xs"
									title="Jalankan sekarang"
									onclick={() => panelStore.runCronJobNow(job.id)}
								>
									<Play size={12} />
									Run
								</button>
								<button
									type="button"
									class="vp-btn vp-btn-ghost p-1.5"
									title={job.enabled ? 'Nonaktifkan' : 'Aktifkan'}
									aria-label="Toggle {job.name}"
									onclick={() => panelStore.toggleCronJob(job.id)}
								>
									<Power size={14} />
								</button>
								<button
									type="button"
									class="vp-btn vp-btn-ghost p-1.5"
									style="color: var(--danger);"
									aria-label="Hapus {job.name}"
									onclick={() => panelStore.deleteCronJob(job.id)}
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
</div>

<Modal
	open={addOpen}
	title="Tambah Cron Job Baru"
	subtitle="Jadwal dieksekusi oleh cron daemon sistem."
	onclose={() => (addOpen = false)}
>
	<form id="add-cron-form" onsubmit={handleAdd} class="space-y-4">
		<label class="block space-y-1.5 text-xs font-medium">
			<span>Nama Tugas</span>
			<!-- svelte-ignore a11y_autofocus -->
			<input
				type="text"
				required
				autofocus
				bind:value={name}
				placeholder="Database Nightly Cleanup"
				class="vp-input w-full"
			/>
		</label>

		<div class="space-y-1.5">
			<span class="block text-xs font-medium">Preset Cepat</span>
			<div class="flex flex-wrap gap-1.5">
				{#each presets as preset (preset.expr)}
					<button
						type="button"
						class="rounded-md border px-2.5 py-1 text-xs"
						style={schedule === preset.expr
							? 'background: var(--accent-soft); color: var(--accent); border-color: var(--accent-border);'
							: 'background: var(--bg-surface-subtle); color: var(--text-secondary); border-color: var(--border-subtle);'}
						onclick={() => {
							schedule = preset.expr;
							humanSchedule = preset.label;
						}}
					>
						{preset.label}
					</button>
				{/each}
			</div>
		</div>

		<div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
			<label class="block space-y-1.5 text-xs font-medium">
				<span>Ekspresi Cron</span>
				<input type="text" required bind:value={schedule} class="vp-input w-full font-mono" />
			</label>
			<label class="block space-y-1.5 text-xs font-medium">
				<span>Jalankan sebagai User</span>
				<select bind:value={user} class="vp-input w-full font-mono">
					<option value="root">root</option>
					<option value="deploy">deploy</option>
					<option value="www-data">www-data</option>
				</select>
			</label>
		</div>

		<label class="block space-y-1.5 text-xs font-medium">
			<span>Command</span>
			<input
				type="text"
				required
				bind:value={command}
				placeholder="/usr/local/bin/backup.sh --quiet"
				class="vp-input w-full font-mono"
			/>
		</label>
	</form>

	{#snippet footer()}
		<button type="button" class="vp-btn vp-btn-secondary" onclick={() => (addOpen = false)}>
			Batal
		</button>
		<button type="submit" form="add-cron-form" class="vp-btn vp-btn-primary">
			Simpan Cron Job
		</button>
	{/snippet}
</Modal>
