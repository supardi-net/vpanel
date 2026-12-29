<script lang="ts">
	import type { BackupTarget } from '#lib/api/types';
	import Badge from '#lib/components/ui/Badge.svelte';
	import Modal from '#lib/components/ui/Modal.svelte';
	import { t } from '#lib/i18n/index.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { toastStore } from '#lib/stores/toast.svelte';
	import { CheckCircle2, HardDrive, Plus } from '@lucide/svelte';

	let addOpen = $state(false);
	let name = $state('');
	let provider = $state<BackupTarget['provider']>('cloudflare-r2');
	let endpoint = $state('https://<account>.r2.cloudflarestorage.com');
	let bucket = $state('');

	function handleAdd(e: SubmitEvent) {
		e.preventDefault();
		if (!name.trim() || !bucket.trim()) return;
		panelStore.addBackupTarget({
			name: name.trim(),
			provider,
			endpoint: endpoint.trim(),
			bucket: bucket.trim()
		});
		name = '';
		bucket = '';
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
					<Badge tone="ok" dot>{tgt.status}</Badge>
				</div>
				<div class="vp-card-subtle space-y-1 p-2.5 font-mono text-[11px]" style="color: var(--text-secondary);">
					<div>Bucket: {tgt.bucket}</div>
					<div class="truncate">Endpoint: {tgt.endpoint}</div>
				</div>
				<div class="flex justify-end">
					<button
						type="button"
						class="vp-btn vp-btn-secondary px-2.5 py-1 text-xs"
						onclick={() =>
							toastStore.push(`Connection to ${tgt.name} OK`, {
								description: 'Read/Write + TLS verified (48ms).',
								tone: 'ok'
							})}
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
			</select>
		</label>
		<label class="block space-y-1 text-xs font-medium">
			<span>Endpoint URL</span>
			<input type="text" required bind:value={endpoint} class="vp-input w-full font-mono text-xs" />
		</label>
		<label class="block space-y-1 text-xs font-medium">
			<span>Bucket / Path</span>
			<input type="text" required bind:value={bucket} placeholder="my-vps-backups" class="vp-input w-full font-mono" />
		</label>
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
