<script lang="ts">
	import { listLiveBackupSnapshotFiles } from '#lib/api/client';
	import type { BackupSnapshot } from '#lib/api/types';
	import Badge from '#lib/components/ui/Badge.svelte';
	import HoldToConfirmButton from '#lib/components/ui/HoldToConfirmButton.svelte';
	import Modal from '#lib/components/ui/Modal.svelte';
	import { t } from '#lib/i18n/index.svelte';
	import { confirmStore } from '#lib/stores/confirm.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { toastStore } from '#lib/stores/toast.svelte';
	import { FolderOpen, RotateCcw, Trash2 } from '@lucide/svelte';

	let restoring = $state<BackupSnapshot | null>(null);
	let restoreMode = $state<'sandbox' | 'original'>('sandbox');
	let browsingSnap = $state<BackupSnapshot | null>(null);
	let browsingFiles = $state<string[]>([]);
	let loadingFiles = $state(false);

	async function openBrowseFiles(snap: BackupSnapshot) {
		browsingSnap = snap;
		browsingFiles = [];
		if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null) {
			loadingFiles = true;
			const res = await listLiveBackupSnapshotFiles(
				panelStore.liveApiBase,
				snap.id,
				panelStore.liveNodeId()
			);
			loadingFiles = false;
			if (res.ok) {
				browsingFiles = res.files;
			} else if (res.message) {
				toastStore.push('Failed listing snapshot files', { description: res.message, tone: 'danger' });
			}
			return;
		}
		browsingFiles = [
			'/srv/vpanel-sandbox/sites/tokobagus.test/index.html',
			'/etc/nginx/conf.d/vpanel-tokobagus.test.conf'
		];
	}

	function confirmRestore() {
		if (!restoring) return;
		panelStore.restoreBackupSnapshot(restoring.id, restoring.shortId, restoreMode);
		restoring = null;
	}
</script>

<div class="space-y-4">
	<div>
		<h3 class="text-sm font-semibold">Encrypted Snapshots & Safe Restore</h3>
		<p class="mt-0.5 text-xs" style="color: var(--text-secondary);">
			Restore into a temporary sandbox directory by default so you can inspect files before overwriting production.
		</p>
	</div>

	<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
	<div tabindex="0" role="region" aria-label="Backup snapshots" class="vp-table-wrapper">
		<table class="vp-table">
			<thead>
				<tr>
					<th>Snapshot ID</th>
					<th>Policy</th>
					<th>Storage Target</th>
					<th>Size / Dedup</th>
					<th>Created</th>
					<th class="text-right">Action</th>
				</tr>
			</thead>
			<tbody>
				{#each panelStore.backup.snapshots as snap (snap.id)}
					<tr>
						<th scope="row" class="font-mono text-xs">{snap.shortId}</th>
						<td class="font-mono text-xs">{snap.policyName}</td>
						<td class="text-xs" style="color: var(--text-secondary);">{snap.targetName}</td>
						<td class="font-mono text-xs" style="color: var(--text-secondary);">
							{snap.sizeMb} MB <Badge tone="ok">-{snap.dedupSavedPercent}%</Badge>
						</td>
						<td class="text-xs" style="color: var(--text-muted);">{snap.createdAt}</td>
						<td>
							<div class="flex items-center justify-end gap-1">
								<button
									type="button"
									class="vp-btn vp-btn-ghost px-2 py-1 text-xs"
									onclick={() => void openBrowseFiles(snap)}
								>
									<FolderOpen size={12} />
									Files
								</button>
								<button
									type="button"
									class="vp-btn vp-btn-secondary px-2.5 py-1 text-xs"
									onclick={() => {
										restoreMode = 'sandbox';
										restoring = snap;
									}}
								>
									<RotateCcw size={12} />
									Restore
								</button>
								<button
									type="button"
									class="vp-btn vp-btn-ghost p-1.5"
									style="color: var(--danger);"
									aria-label="Prune snapshot {snap.shortId}"
									onclick={async () => {
										const ok = await confirmStore.ask({
											title: 'Delete Encrypted Backup Snapshot?',
											description:
												'Permanently prunes this encrypted snapshot from the backup repository.',
											target: `${snap.shortId} (${snap.policyName} · ${snap.sizeMb} MB)`,
											consequence:
												'Once pruned, this point-in-time recovery snapshot cannot be restored.',
											confirmLabel: 'Hold to Prune Snapshot',
											mode: 'hold'
										});
										if (ok) panelStore.removeBackupSnapshot(snap.id);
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

<Modal
	open={restoring !== null}
	title={restoring ? `Restore Snapshot ${restoring.shortId}` : ''}
	subtitle={restoring?.policyName}
	onclose={() => (restoring = null)}
>
	<div class="space-y-3 text-xs">
		<label class="vp-card-subtle flex items-start gap-2.5 p-3">
			<input type="radio" bind:group={restoreMode} value="sandbox" class="mt-0.5 accent-indigo-500" />
			<span>
				<strong class="block font-semibold">Restore to Safe Sandbox Directory (Recommended)</strong>
				<span style="color: var(--text-secondary);">
					Extracts to <code class="font-mono">/tmp/vpanel-restore-{restoring?.shortId}</code> without touching live files.
				</span>
			</span>
		</label>
		<label class="vp-card-subtle flex items-start gap-2.5 p-3">
			<input type="radio" bind:group={restoreMode} value="original" class="mt-0.5 accent-indigo-500" />
			<span>
				<strong class="block font-semibold">Overwrite Original Locations</strong>
				<span style="color: var(--text-secondary);">
					Directly restores files over their original paths on disk.
				</span>
			</span>
		</label>
	</div>

	{#snippet footer()}
		<button type="button" class="vp-btn vp-btn-secondary" onclick={() => (restoring = null)}>
			{t('common.cancel')}
		</button>
		{#if restoreMode === 'original'}
			<HoldToConfirmButton
				label="Hold to Overwrite Live Files"
				tone="danger"
				onconfirm={confirmRestore}
			/>
		{:else}
			<button type="button" class="vp-btn vp-btn-primary" onclick={confirmRestore}>
				<RotateCcw size={14} />
				Start Restore
			</button>
		{/if}
	{/snippet}
</Modal>

<Modal
	open={browsingSnap !== null}
	title={browsingSnap ? `Snapshot Files — ${browsingSnap.shortId}` : 'Snapshot Files'}
	subtitle="Live listing from restic ls (up to 250 entries)"
	size="lg"
	onclose={() => (browsingSnap = null)}
>
	{#if loadingFiles}
		<div class="space-y-2" aria-busy="true">
			{#each [1, 2, 3, 4] as row (row)}
				<div class="vp-skeleton h-6 w-full rounded"></div>
			{/each}
		</div>
	{:else if browsingFiles.length === 0}
		<p class="py-6 text-center text-xs" style="color: var(--text-muted);">
			No files listed in this snapshot.
		</p>
	{:else}
		<div
			class="max-h-72 overflow-auto rounded-lg border p-3 font-mono text-[11px] leading-relaxed"
			style="background: var(--bg-surface-subtle); border-color: var(--border-subtle);"
		>
			{#each browsingFiles as file, idx (idx)}
				<div class="py-0.5 break-all">{file}</div>
			{/each}
		</div>
	{/if}
	{#snippet footer()}
		<button type="button" class="vp-btn vp-btn-primary" onclick={() => (browsingSnap = null)}>
			Close
		</button>
	{/snippet}
</Modal>
