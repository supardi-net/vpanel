<script lang="ts">
	import Badge from '#lib/components/ui/Badge.svelte';
	import { confirmStore } from '#lib/stores/confirm.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { Info, Plus, ShieldCheck, Trash2 } from '@lucide/svelte';

	const ignoreIps = $derived(panelStore.fail2ban.ignoreIps);
	let newCidr = $state('');

	function addAllowIp(event: SubmitEvent) {
		event.preventDefault();
		const clean = newCidr.trim();
		if (!clean || ignoreIps.includes(clean)) return;
		panelStore.updateFail2BanIgnoreIps([...ignoreIps, clean]);
		newCidr = '';
	}

	async function removeAllowIp(cidr: string) {
		if (cidr === '127.0.0.1/8' || cidr === '::1') return;
		const ok = await confirmStore.ask({
			title: 'Remove Trusted Allowlist IP?',
			description:
				'This IP/CIDR will no longer be exempt from Fail2Ban intrusion jails.',
			target: cidr,
			confirmLabel: 'Remove IP'
		});
		if (!ok) return;
		panelStore.updateFail2BanIgnoreIps(ignoreIps.filter((i) => i !== cidr));
	}
</script>

<div class="space-y-5">
	<div class="vp-card p-5 space-y-4">
		<div>
			<div class="flex items-center gap-2">
				<ShieldCheck size={16} style="color: var(--ok);" />
				<h3 class="text-sm font-semibold">Trusted Allowlist (ignoreip)</h3>
			</div>
			<p class="mt-1 text-xs" style="color: var(--text-secondary);">
				Addresses listed here will <strong>never</strong> be banned by any Fail2Ban jail—add your office static IP, VPN subnet, or monitoring node.
			</p>
		</div>

		<form class="flex flex-col gap-2 sm:flex-row" onsubmit={addAllowIp}>
			<input
				type="text"
				class="vp-input font-mono flex-1"
				aria-label="Trusted IP or CIDR"
				placeholder="e.g. 10.100.0.0/24 or 198.51.100.42"
				required
				bind:value={newCidr}
			/>
			<button type="submit" class="vp-btn vp-btn-primary shrink-0">
				<Plus size={14} />
				Add to Allowlist
			</button>
		</form>

		<div class="space-y-2">
			{#each ignoreIps as cidr (cidr)}
				<div
					class="flex items-center justify-between gap-3 rounded-xl border px-4 py-2.5"
					style="border-color: var(--border-subtle); background: var(--bg-surface-subtle);"
				>
					<div class="flex items-center gap-2.5">
						<span class="font-mono text-xs font-semibold">{cidr}</span>
						{#if cidr === '127.0.0.1/8' || cidr === '::1'}
							<Badge tone="ok">System Loopback (Protected)</Badge>
						{:else}
							<Badge tone="neutral">Trusted CIDR</Badge>
						{/if}
					</div>
					{#if cidr !== '127.0.0.1/8' && cidr !== '::1'}
						<button
							type="button"
							class="vp-btn vp-btn-ghost p-1.5"
							aria-label={`Remove ${cidr} from allowlist`}
							onclick={() => removeAllowIp(cidr)}
						>
							<Trash2 size={14} style="color: var(--danger);" />
						</button>
					{/if}
				</div>
			{/each}
		</div>
	</div>

	<div
		class="rounded-xl border p-4 flex items-start gap-2.5 text-xs"
		style="border-color: var(--border-subtle); background: var(--bg-surface-subtle); color: var(--text-secondary);"
	>
		<Info size={15} class="mt-0.5 shrink-0" style="color: var(--accent);" />
		<p>
			Loopback interfaces (<code class="font-mono">127.0.0.1/8</code> and <code class="font-mono">::1</code>) are permanently protected by vPanel to prevent internal service self-lockouts.
		</p>
	</div>
</div>
