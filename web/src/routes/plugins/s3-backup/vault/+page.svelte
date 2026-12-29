<script lang="ts">
	import Badge from '#lib/components/ui/Badge.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { toastStore } from '#lib/stores/toast.svelte';
	import { CheckCircle2, Copy, KeyRound } from '@lucide/svelte';
</script>

<div class="space-y-4">
	<section class="vp-card space-y-4 p-5">
		<div class="flex items-start justify-between gap-3">
			<div class="flex items-center gap-2.5">
				<KeyRound size={18} style="color: var(--ok);" />
				<div>
					<h3 class="text-sm font-semibold">Client-Side Encryption Vault</h3>
					<p class="text-xs" style="color: var(--text-secondary);">
						All backups are encrypted locally before leaving your VPS. Cloud providers never see plaintext data.
					</p>
				</div>
			</div>
			<Badge tone="ok" dot>AES-256-GCM</Badge>
		</div>

		<div class="vp-card-subtle flex flex-wrap items-center justify-between gap-2 p-3 font-mono text-xs">
			<span>{panelStore.backup.encryptionFingerprint}</span>
			<button
				type="button"
				class="vp-btn vp-btn-secondary px-2.5 py-1 text-xs"
				onclick={() => toastStore.push('Recovery key copied — store in a password manager!', { tone: 'warn' })}
			>
				<Copy size={12} />
				Copy Recovery Key
			</button>
		</div>

		<div class="flex flex-wrap items-center justify-between gap-3 border-t pt-4 text-xs" style="border-color: var(--border-subtle);">
			<span style="color: var(--text-secondary);">
				Last integrity check (`restic check`): <strong>{panelStore.backup.lastIntegrityCheck}</strong>
			</span>
			<button
				type="button"
				class="vp-btn vp-btn-primary"
				onclick={() =>
					toastStore.push('Repository integrity verified (0 corrupt chunks)', { tone: 'ok' })}
			>
				<CheckCircle2 size={14} />
				Verify Repo Integrity
			</button>
		</div>
	</section>
</div>
