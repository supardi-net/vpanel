<script lang="ts">
	import { updateLiveBackupTarget } from '#lib/api/client';
	import type { BackupTarget } from '#lib/api/types';
	import Badge from '#lib/components/ui/Badge.svelte';
	import Modal from '#lib/components/ui/Modal.svelte';
	import { t } from '#lib/i18n/index.svelte';
	import { confirmStore } from '#lib/stores/confirm.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { toastStore } from '#lib/stores/toast.svelte';
	import { CheckCircle2, HardDrive, KeyRound, Plus, Save, Trash2 } from '@lucide/svelte';

	let addOpen = $state(false);
	let name = $state('');
	let provider = $state<BackupTarget['provider']>('cloudflare-r2');
	let endpoint = $state('https://<account>.r2.cloudflarestorage.com');
	let bucket = $state('');
	let accessKey = $state('');
	let secretKey = $state('');

	let editingTgt = $state<BackupTarget | null>(null);
	let editName = $state('');
	let editEndpoint = $state('');
	let editBucket = $state('');
	let editAccessKey = $state('');
	let editSecretKey = $state('');
	let savingTgt = $state(false);

	function openEditTarget(tgt: BackupTarget) {
		editingTgt = tgt;
		editName = tgt.name;
		editEndpoint = tgt.endpoint;
		editBucket = tgt.bucket;
		editAccessKey = '';
		editSecretKey = '';
	}

	async function handleSaveTarget(e: SubmitEvent) {
		e.preventDefault();
		if (!editingTgt || !editName.trim() || !editBucket.trim()) return;
		const patch = {
			name: editName.trim(),
			endpoint: editingTgt.provider === 'local' ? undefined : editEndpoint.trim(),
			bucket: editBucket.trim(),
			accessKey: editAccessKey.trim() || undefined,
			secretKey: editSecretKey.trim() || undefined
		};
		if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null) {
			savingTgt = true;
			const res = await updateLiveBackupTarget(
				panelStore.liveApiBase,
				editingTgt.id,
				patch,
				panelStore.liveNodeId()
			);
			savingTgt = false;
			if (!res.ok) {
				toastStore.push('Target update failed', { description: res.message, tone: 'danger' });
				return;
			}
			await panelStore.refreshLiveServer(panelStore.activeServerId);
			toastStore.push(res.message, { tone: 'ok' });
			editingTgt = null;
			return;
		}
		const found = panelStore.backup.targets.find((x) => x.id === editingTgt?.id);
		if (found) {
			found.name = patch.name;
			found.bucket = patch.bucket;
			if (patch.endpoint) found.endpoint = patch.endpoint;
		}
		toastStore.push(`Updated target '${patch.name}'`, { tone: 'ok' });
		editingTgt = null;
	}

	function handleAdd(e: SubmitEvent) {
		e.preventDefault();
		if (!name.trim() || !bucket.trim()) return;
		panelStore.addBackupTarget({
			name: name.trim(),
			provider,
			endpoint: provider === 'local' ? 'local://disk' : endpoint.trim(),
			bucket: bucket.trim(),
			accessKey: accessKey.trim() || undefined,
			secretKey: secretKey.trim() || undefined
		});
		name = '';
		bucket = '';
		accessKey = '';
		secretKey = '';
		addOpen = false;
	}
</script>

<div class="space-y-4">
	<div class="flex flex-col justify-between gap-3 sm:flex-row sm:items-center">
		<div>
			<h3 class="text-sm font-semibold">Offsite Cloud Storage Targets</h3>
			<p class="mt-0.5 text-xs" style="color: var(--text-secondary);">
				Connect Cloudflare R2 (zero egress fees), Amazon S3, Backblaze B2, or remote SFTP.
			</p>
		</div>
		<button type="button" class="vp-btn vp-btn-primary self-start sm:self-auto" onclick={() => (addOpen = true)}>
			<Plus size={14} />
			Add Target
		</button>
	</div>

	<div class="grid grid-cols-1 gap-3 md:grid-cols-2">
		{#each panelStore.backup.targets as tgt (tgt.id)}
			<article class="vp-card space-y-3 p-4">
				<div class="flex items-start justify-between gap-2">
					<div class="flex items-center gap-2.5">
						<div class="flex size-9 items-center justify-center rounded-lg" style="background: var(--bg-surface-subtle); color: var(--accent);">
							<HardDrive size={16} />
						</div>
						<div>
							<h4 class="text-sm font-semibold">{tgt.name}</h4>
							<p class="font-mono text-[11px]" style="color: var(--text-muted);">{tgt.provider}</p>
						</div>
					</div>
					<Badge tone={tgt.status === 'connected' ? 'ok' : 'danger'} dot>{tgt.status}</Badge>
				</div>
				<div class="vp-card-subtle space-y-1 p-2.5 font-mono text-[11px]" style="color: var(--text-secondary);">
					<div>Bucket / Path: {tgt.bucket}</div>
					<div class="truncate">Endpoint: {tgt.endpoint}</div>
				</div>
				<div class="flex items-center justify-end gap-1.5">
					<button
						type="button"
						class="vp-btn vp-btn-ghost p-1.5"
						style="color: var(--danger);"
						aria-label="Remove target {tgt.name}"
						onclick={async () => {
							const ok = await confirmStore.ask({
								title: 'Remove Backup Storage Target?',
								description:
									'Disconnects this storage target and deletes its stored credentials. Existing encrypted snapshots on the remote/disk remain untouched.',
								target: `${tgt.name} (${tgt.bucket})`,
								confirmLabel: 'Remove Target'
							});
							if (ok) panelStore.removeBackupTarget(tgt.id);
						}}
					>
						<Trash2 size={14} />
					</button>
					<button
						type="button"
						class="vp-btn vp-btn-ghost p-1.5"
						aria-label="Edit target & credentials for {tgt.name}"
						title="Edit / Rotate Credentials"
						onclick={() => openEditTarget(tgt)}
					>
						<KeyRound size={14} />
					</button>
					<button
						type="button"
						class="vp-btn vp-btn-secondary px-2.5 py-1 text-xs"
						onclick={() => panelStore.testBackupTarget(tgt.id, tgt.name)}
					>
						<CheckCircle2 size={12} />
						Test Connection
					</button>
				</div>
			</article>
		{/each}
	</div>
</div>

<Modal open={addOpen} title="Add Cloud Storage Target" onclose={() => (addOpen = false)}>
	<form id="add-backup-target-form" onsubmit={handleAdd} class="space-y-3.5">
		<label class="block space-y-1 text-xs font-medium">
			<span>Target Name</span>
			<!-- svelte-ignore a11y_autofocus -->
			<input type="text" required autofocus bind:value={name} placeholder="AWS S3 Singapore" class="vp-input w-full" />
		</label>
		<label class="block space-y-1 text-xs font-medium">
			<span>Provider</span>
			<select bind:value={provider} class="vp-input w-full">
				<option value="cloudflare-r2">Cloudflare R2 (Recommended)</option>
				<option value="aws-s3">Amazon S3</option>
				<option value="backblaze-b2">Backblaze B2</option>
				<option value="sftp">Remote SFTP</option>
				<option value="local">Local Encrypted Restic Disk</option>
			</select>
		</label>
		{#if provider !== 'local'}
			<label class="block space-y-1 text-xs font-medium">
				<span>Endpoint URL</span>
				<input type="text" required bind:value={endpoint} class="vp-input w-full font-mono text-xs" />
			</label>
		{/if}
		<label class="block space-y-1 text-xs font-medium">
			<span>{provider === 'local' ? 'Local Repository Directory' : 'Bucket / Path'}</span>
			<input
				type="text"
				required
				bind:value={bucket}
				placeholder={provider === 'local' ? '/srv/vpanel-sandbox/backups/restic-extra' : 'my-vps-backups'}
				class="vp-input w-full font-mono"
			/>
		</label>
		{#if provider === 'cloudflare-r2' || provider === 'aws-s3' || provider === 'backblaze-b2'}
			<div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
				<label class="block space-y-1 text-xs font-medium">
					<span>Access Key ID (Stored 0600)</span>
					<input type="text" bind:value={accessKey} placeholder="AKIA..." class="vp-input w-full font-mono text-xs" />
				</label>
				<label class="block space-y-1 text-xs font-medium">
					<span>Secret Access Key</span>
					<input type="password" bind:value={secretKey} placeholder="••••••••" class="vp-input w-full font-mono text-xs" />
				</label>
			</div>
		{/if}
	</form>

	{#snippet footer()}
		<button type="button" class="vp-btn vp-btn-secondary" onclick={() => (addOpen = false)}>
			{t('common.cancel')}
		</button>
		<button type="submit" form="add-backup-target-form" class="vp-btn vp-btn-primary">
			Connect Target
		</button>
	{/snippet}
</Modal>

<Modal
	open={editingTgt !== null}
	title={editingTgt ? `Edit Target — ${editingTgt.name}` : 'Edit Target'}
	subtitle="Update endpoint/bucket or rotate S3/R2/B2 credentials (stored chmod 0600)."
	onclose={() => (editingTgt = null)}
>
	<form id="edit-backup-target-form" onsubmit={handleSaveTarget} class="space-y-3.5">
		<label class="block space-y-1 text-xs font-medium">
			<span>Target Name</span>
			<!-- svelte-ignore a11y_autofocus -->
			<input type="text" required autofocus bind:value={editName} class="vp-input w-full" />
		</label>
		{#if editingTgt && editingTgt.provider !== 'local'}
			<label class="block space-y-1 text-xs font-medium">
				<span>Endpoint URL</span>
				<input type="text" required bind:value={editEndpoint} class="vp-input w-full font-mono text-xs" />
			</label>
		{/if}
		<label class="block space-y-1 text-xs font-medium">
			<span>{editingTgt?.provider === 'local' ? 'Local Repository Directory' : 'Bucket / Path'}</span>
			<input type="text" required bind:value={editBucket} class="vp-input w-full font-mono" />
		</label>
		{#if editingTgt && (editingTgt.provider === 'cloudflare-r2' || editingTgt.provider === 'aws-s3' || editingTgt.provider === 'backblaze-b2')}
			<div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
				<label class="block space-y-1 text-xs font-medium">
					<span>New Access Key ID (optional)</span>
					<input type="text" bind:value={editAccessKey} placeholder="Leave blank to keep" class="vp-input w-full font-mono text-xs" />
				</label>
				<label class="block space-y-1 text-xs font-medium">
					<span>New Secret Access Key</span>
					<input type="password" bind:value={editSecretKey} placeholder="Leave blank to keep" class="vp-input w-full font-mono text-xs" />
				</label>
			</div>
		{/if}
	</form>
	{#snippet footer()}
		<button type="button" class="vp-btn vp-btn-secondary" onclick={() => (editingTgt = null)}>
			{t('common.cancel')}
		</button>
		<button type="submit" form="edit-backup-target-form" class="vp-btn vp-btn-primary" disabled={savingTgt}>
			<Save size={14} />
			{savingTgt ? 'Saving…' : 'Save Changes'}
		</button>
	{/snippet}
</Modal>
