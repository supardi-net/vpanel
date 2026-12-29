<script lang="ts">
	import Badge from '#lib/components/ui/Badge.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { toastStore } from '#lib/stores/toast.svelte';
	import { Copy, ShieldCheck } from '@lucide/svelte';

	async function copyDs(val: string) {
		try {
			await navigator.clipboard.writeText(val);
			toastStore.push('DNSSEC DS record copied', { tone: 'ok' });
		} catch {
			toastStore.push('Could not copy automatically', { tone: 'warn' });
		}
	}
</script>

<div class="space-y-4">
	<div>
		<h3 class="text-sm font-semibold">DNSSEC Key Management</h3>
		<p class="mt-0.5 text-xs" style="color: var(--text-secondary);">
			Sign zones with ECDSA P-256 (Algorithm 13) and copy the DS record into your domain registrar.
		</p>
	</div>

	<div class="space-y-3">
		{#each panelStore.powerdns.zones as z (z.id)}
			<article class="vp-card space-y-3 p-4">
				<div class="flex flex-wrap items-center justify-between gap-2">
					<div class="flex items-center gap-2">
						<ShieldCheck size={16} style={z.dnssecEnabled ? 'color: var(--ok);' : 'color: var(--text-muted);'} />
						<span class="font-mono text-sm font-semibold">{z.domain}</span>
						<Badge tone={z.dnssecEnabled ? 'ok' : 'warn'}>{z.dnssecEnabled ? 'Signed' : 'Unsigned'}</Badge>
					</div>
					<div class="flex items-center gap-2">
						{#if z.dnssecEnabled}
							<button
								type="button"
								class="vp-btn vp-btn-secondary px-2.5 py-1 text-xs"
								onclick={() => void copyDs(z.dsRecord)}
							>
								<Copy size={12} />
								Copy DS Record
							</button>
						{/if}
						<button
							type="button"
							class="vp-btn vp-btn-secondary px-2.5 py-1 text-xs"
							onclick={() => panelStore.toggleDnsZoneSec(z.id)}
						>
							{z.dnssecEnabled ? 'Disable DNSSEC' : 'Enable DNSSEC'}
						</button>
					</div>
				</div>
				{#if z.dnssecEnabled}
					<code
						class="block overflow-x-auto rounded-lg px-3 py-2 font-mono text-[11px]"
						style="background: var(--bg-surface-subtle); color: var(--text-secondary);"
					>
						{z.dsRecord}
					</code>
				{/if}
			</article>
		{/each}
	</div>
</div>
