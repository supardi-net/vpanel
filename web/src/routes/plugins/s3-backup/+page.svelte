<script lang="ts">
	import { updateLiveBackupPolicy } from '#lib/api/client';
	import type { BackupPolicy } from '#lib/api/types';
	import Badge from '#lib/components/ui/Badge.svelte';
	import Modal from '#lib/components/ui/Modal.svelte';
	import { t } from '#lib/i18n/index.svelte';
	import { confirmStore } from '#lib/stores/confirm.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { toastStore } from '#lib/stores/toast.svelte';
	import { Pencil, Play, Plus, Save, Trash2 } from '@lucide/svelte';

	let addOpen = $state(false);
	let name = $state('');
	let sources = $state('/etc/vpanel, /var/www');
	let targetId = $state(panelStore.backup.targets[0]?.id ?? 'tgt-1');
	let schedule = $state('0 2 * * *');
	let retentionDaily = $state(7);
	let retentionWeekly = $state(4);

	let editingPol = $state<BackupPolicy | null>(null);
	let editName = $state('');
	let editSources = $state('');
	let editSchedule = $state('0 2 * * *');
	let editDaily = $state(7);
	let editWeekly = $state(4);
	let savingEdit = $state(false);

	function openEditPolicy(pol: BackupPolicy) {
		editingPol = pol;
		editName = pol.name;
		editSources = pol.sources;
		editSchedule = pol.schedule;
		editDaily = pol.retentionDaily;
		editWeekly = pol.retentionWeekly;
	}

	async function handleSavePolicy(e: SubmitEvent) {
		e.preventDefault();
		if (!editingPol || !editName.trim() || !editSources.trim()) return;
		const patch = {
			name: editName.trim(),
			sources: editSources.trim(),
			schedule: editSchedule,
			retentionDaily: Number(editDaily) || 7,
			retentionWeekly: Number(editWeekly) || 4
		};
		if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null) {
			savingEdit = true;
			const res = await updateLiveBackupPolicy(
				panelStore.liveApiBase,
				editingPol.id,
				patch,
				panelStore.liveNodeId()
			);
			savingEdit = false;
			if (!res.ok) {
				toastStore.push('Policy update failed', { description: res.message, tone: 'danger' });
				return;
			}
			await panelStore.refreshLiveServer(panelStore.activeServerId);
			toastStore.push(res.message, { tone: 'ok' });
			editingPol = null;
			return;
		}
		const found = panelStore.backup.policies.find((p) => p.id === editingPol?.id);
		if (found) Object.assign(found, patch);
		toastStore.push(`Updated policy '${patch.name}'`, { tone: 'ok' });
		editingPol = null;
	}

	function targetNameFor(id: string): string {
		return panelStore.backup.targets.find((t) => t.id === id)?.name ?? 'S3 Target';
	}

	function handleAdd(e: SubmitEvent) {
		e.preventDefault();
		if (!name.trim() || !sources.trim()) return;
		panelStore.addBackupPolicy({
			name: name.trim(),
			sources: sources.trim(),
			targetId,
			schedule,
			retentionDaily: Number(retentionDaily) || 7,
			retentionWeekly: Number(retentionWeekly) || 4
		});
		name = '';
		addOpen = false;
	}
</script>

<div class="space-y-5">
	<div class="flex flex-col justify-between gap-3 sm:flex-row sm:items-center">
		<div>
			<h3 class="text-sm font-semibold">Scheduled Backup Policies</h3>
			<p class="mt-0.5 text-xs" style="color: var(--text-secondary);">
				Deduplicated, client-side AES-256 encrypted backups with automatic GFS retention pruning.
			</p>
		</div>
		<button type="button" class="vp-btn vp-btn-primary self-start sm:self-auto" onclick={() => (addOpen = true)}>
			<Plus size={14} />
			Add Backup Policy
		</button>
	</div>

	<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
	<div tabindex="0" role="region" aria-label="Backup policies" class="vp-table-wrapper">
		<table class="vp-table">
			<thead>
				<tr>
					<th>Policy & Sources</th>
					<th>Target</th>
					<th>Schedule & Retention</th>
					<th>Last Run</th>
					<th class="text-right">Actions</th>
				</tr>
			</thead>
			<tbody>
				{#each panelStore.backup.policies as pol (pol.id)}
					<tr>
						<th scope="row">
							<div class="font-mono text-xs font-semibold">{pol.name}</div>
							<div class="font-mono text-[11px] font-normal" style="color: var(--text-secondary);">
								{pol.sources}
							</div>
						</th>
						<td class="text-xs" style="color: var(--text-secondary);">{targetNameFor(pol.targetId)}</td>
						<td class="font-mono text-xs" style="color: var(--text-secondary);">
							<div>{pol.schedule}</div>
							<div class="text-[11px]" style="color: var(--text-muted);">
								Keep {pol.retentionDaily}d / {pol.retentionWeekly}w
							</div>
						</td>
						<td>
							<Badge tone="ok" dot>{pol.lastRun}</Badge>
						</td>
						<td>
							<div class="flex items-center justify-end gap-1">
								<button
									type="button"
									class="vp-btn vp-btn-secondary px-2.5 py-1 text-xs"
									onclick={() => panelStore.runBackupPolicyNow(pol.id)}
								>
									<Play size={12} />
									Run Now
								</button>
								<button
									type="button"
									class="vp-btn vp-btn-ghost p-1.5"
									aria-label="Edit policy {pol.name}"
									title="Edit Policy"
									onclick={() => openEditPolicy(pol)}
								>
									<Pencil size={14} />
								</button>
								<button
									type="button"
									class="vp-btn vp-btn-ghost p-1.5"
									style="color: var(--danger);"
									aria-label="Delete policy {pol.name}"
									onclick={async () => {
										const ok = await confirmStore.ask({
											title: 'Delete Backup Policy?',
											description:
												'Stops future scheduled encrypted backups for this policy. Existing snapshots in storage remain intact.',
											target: `${pol.name} (${pol.schedule})`,
											confirmLabel: 'Delete Policy'
										});
										if (ok) panelStore.removeBackupPolicy(pol.id);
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
</div>

<Modal open={addOpen} title="Add Encrypted Backup Policy" onclose={() => (addOpen = false)}>
	<form id="add-backup-policy-form" onsubmit={handleAdd} class="space-y-4">
		<label class="block space-y-1.5 text-xs font-medium">
			<span>Policy Name</span>
			<!-- svelte-ignore a11y_autofocus -->
			<input type="text" required autofocus bind:value={name} placeholder="daily-mail-vhosts" class="vp-input w-full font-mono" />
		</label>
		<label class="block space-y-1.5 text-xs font-medium">
			<span>Source Paths or DB URI</span>
			<input type="text" required bind:value={sources} class="vp-input w-full font-mono" />
		</label>
		<div class="grid grid-cols-2 gap-3">
			<label class="block space-y-1.5 text-xs font-medium">
				<span>Storage Target</span>
				<select bind:value={targetId} class="vp-input w-full">
					{#each panelStore.backup.targets as tgt (tgt.id)}
						<option value={tgt.id}>{tgt.name}</option>
					{/each}
				</select>
			</label>
			<label class="block space-y-1.5 text-xs font-medium">
				<span>Schedule</span>
				<select bind:value={schedule} class="vp-input w-full font-mono">
					<option value="0 * * * *">Hourly (0 * * * *)</option>
					<option value="0 2 * * *">Daily 02:00 (0 2 * * *)</option>
					<option value="0 4 * * 0">Weekly Sun 04:00</option>
				</select>
			</label>
		</div>
		<div class="grid grid-cols-2 gap-3">
			<label class="block space-y-1.5 text-xs font-medium">
				<span>Keep Daily Snapshots</span>
				<input type="number" min="1" max="90" bind:value={retentionDaily} class="vp-input w-full font-mono" />
			</label>
			<label class="block space-y-1.5 text-xs font-medium">
				<span>Keep Weekly Snapshots</span>
				<input type="number" min="1" max="52" bind:value={retentionWeekly} class="vp-input w-full font-mono" />
			</label>
		</div>
	</form>

	{#snippet footer()}
		<button type="button" class="vp-btn vp-btn-secondary" onclick={() => (addOpen = false)}>
			{t('common.cancel')}
		</button>
		<button type="submit" form="add-backup-policy-form" class="vp-btn vp-btn-primary">
			<Plus size={14} />
			Create Policy
		</button>
	{/snippet}
</Modal>

<Modal open={editingPol !== null} title="Edit Backup Policy" onclose={() => (editingPol = null)}>
	<form id="edit-backup-policy-form" onsubmit={handleSavePolicy} class="space-y-4">
		<label class="block space-y-1.5 text-xs font-medium">
			<span>Policy Name</span>
			<!-- svelte-ignore a11y_autofocus -->
			<input type="text" required autofocus bind:value={editName} class="vp-input w-full font-mono" />
		</label>
		<label class="block space-y-1.5 text-xs font-medium">
			<span>Source Paths</span>
			<input type="text" required bind:value={editSources} class="vp-input w-full font-mono" />
		</label>
		<label class="block space-y-1.5 text-xs font-medium">
			<span>Schedule</span>
			<select bind:value={editSchedule} class="vp-input w-full font-mono">
				<option value="0 * * * *">Hourly (0 * * * *)</option>
				<option value="0 2 * * *">Daily 02:00 (0 2 * * *)</option>
				<option value="0 4 * * 0">Weekly Sun 04:00</option>
			</select>
		</label>
		<div class="grid grid-cols-2 gap-3">
			<label class="block space-y-1.5 text-xs font-medium">
				<span>Keep Daily</span>
				<input type="number" min="1" max="365" bind:value={editDaily} class="vp-input w-full font-mono" />
			</label>
			<label class="block space-y-1.5 text-xs font-medium">
				<span>Keep Weekly</span>
				<input type="number" min="0" max="104" bind:value={editWeekly} class="vp-input w-full font-mono" />
			</label>
		</div>
	</form>
	{#snippet footer()}
		<button type="button" class="vp-btn vp-btn-secondary" onclick={() => (editingPol = null)}>
			{t('common.cancel')}
		</button>
		<button type="submit" form="edit-backup-policy-form" class="vp-btn vp-btn-primary" disabled={savingEdit}>
			<Save size={14} />
			{savingEdit ? 'Saving…' : 'Save Policy'}
		</button>
	{/snippet}
</Modal>
