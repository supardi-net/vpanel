<script lang="ts">
	import type { PowerDnsConfig } from '#lib/api/types';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { Save } from '@lucide/svelte';

	let primaryNs = $state(panelStore.powerdns.config.primaryNs);
	let secondaryNs = $state(panelStore.powerdns.config.secondaryNs);
	let defaultTtl = $state(panelStore.powerdns.config.defaultTtl);
	let dnssecAlgorithm = $state<PowerDnsConfig['dnssecAlgorithm']>(
		panelStore.powerdns.config.dnssecAlgorithm
	);
	let axfrText = $state(panelStore.powerdns.config.axfrAllowedIps.join(', '));

	function handleSave(e: SubmitEvent) {
		e.preventDefault();
		panelStore.updatePowerDnsConfig({
			primaryNs: primaryNs.trim(),
			secondaryNs: secondaryNs.trim(),
			defaultTtl: Number(defaultTtl) || 300,
			dnssecAlgorithm,
			axfrAllowedIps: axfrText
				.split(',')
				.map((s) => s.trim())
				.filter(Boolean)
		});
	}
</script>

<form onsubmit={handleSave} class="vp-card space-y-4 p-5">
	<div>
		<h3 class="text-sm font-semibold">Nameservers & Zone Transfer (AXFR) Security</h3>
		<p class="mt-0.5 text-xs" style="color: var(--text-secondary);">
			Restrict AXFR transfers strictly to your secondary nameserver IPs to prevent zone enumeration.
		</p>
	</div>

	<div class="grid grid-cols-1 gap-4 sm:grid-cols-2">
		<label class="block space-y-1.5 text-xs font-medium">
			<span>Primary Nameserver (NS1)</span>
			<input type="text" bind:value={primaryNs} class="vp-input w-full font-mono" />
		</label>
		<label class="block space-y-1.5 text-xs font-medium">
			<span>Secondary Nameserver (NS2)</span>
			<input type="text" bind:value={secondaryNs} class="vp-input w-full font-mono" />
		</label>
	</div>

	<div class="grid grid-cols-1 gap-4 sm:grid-cols-2">
		<label class="block space-y-1.5 text-xs font-medium">
			<span>Default TTL (seconds)</span>
			<input type="number" min="60" max="86400" bind:value={defaultTtl} class="vp-input w-full font-mono" />
		</label>
		<label class="block space-y-1.5 text-xs font-medium">
			<span>DNSSEC Signing Algorithm</span>
			<select bind:value={dnssecAlgorithm} class="vp-input w-full font-mono">
				<option value="ECDSAP256SHA256">ECDSAP256SHA256 (Recommended)</option>
				<option value="ED25519">ED25519</option>
			</select>
		</label>
	</div>

	<label class="block space-y-1.5 text-xs font-medium">
		<span>AXFR Allowlist CIDRs (comma-separated)</span>
		<input type="text" bind:value={axfrText} placeholder="128.199.142.88/32" class="vp-input w-full font-mono" />
	</label>

	<div class="flex justify-end">
		<button type="submit" class="vp-btn vp-btn-primary">
			<Save size={14} />
			Save DNS Settings
		</button>
	</div>
</form>
