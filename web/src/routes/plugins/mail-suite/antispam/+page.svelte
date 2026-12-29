<script lang="ts">
	import type { MailAntiSpamConfig } from '#lib/api/types';
	import Badge from '#lib/components/ui/Badge.svelte';
	import { confirmStore } from '#lib/stores/confirm.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { Plus, Save, Shield, Trash2 } from '@lucide/svelte';

	let preset = $state<MailAntiSpamConfig['preset']>(panelStore.mail.antiSpam.preset);
	let rspamdEnabled = $state(panelStore.mail.antiSpam.rspamdEnabled);
	let greylisting = $state(panelStore.mail.antiSpam.greylisting);
	let clamavEnabled = $state(panelStore.mail.antiSpam.clamavEnabled);
	let addHeaderScore = $state(panelStore.mail.antiSpam.addHeaderScore);
	let rejectScore = $state(panelStore.mail.antiSpam.rejectScore);
	let newAllow = $state('');
	let newBlock = $state('');

	function applyPreset(next: MailAntiSpamConfig['preset']) {
		preset = next;
		if (next === 'standard') {
			rspamdEnabled = true;
			greylisting = true;
			addHeaderScore = 6.0;
			rejectScore = 15.0;
		} else if (next === 'strict') {
			rspamdEnabled = true;
			greylisting = true;
			addHeaderScore = 4.0;
			rejectScore = 10.0;
		}
	}

	function handleSave(e: SubmitEvent) {
		e.preventDefault();
		panelStore.updateMailAntiSpam({
			preset,
			rspamdEnabled,
			greylisting,
			clamavEnabled,
			addHeaderScore: Number(addHeaderScore) || 6.0,
			rejectScore: Number(rejectScore) || 15.0
		});
	}

	function addAllowEntry() {
		const v = newAllow.trim();
		if (!v) return;
		panelStore.updateMailAntiSpam({
			allowlist: [...panelStore.mail.antiSpam.allowlist, v]
		});
		newAllow = '';
	}

	function addBlockEntry() {
		const v = newBlock.trim();
		if (!v) return;
		panelStore.updateMailAntiSpam({
			blocklist: [...panelStore.mail.antiSpam.blocklist, v]
		});
		newBlock = '';
	}
</script>

<div class="space-y-5">
	<!-- Beginner-Friendly Security Presets -->
	<form onsubmit={handleSave} class="vp-card space-y-5 p-5">
		<div class="flex flex-wrap items-center justify-between gap-2">
			<div class="flex items-center gap-2">
				<Shield size={16} style="color: var(--accent);" />
				<div>
					<h3 class="text-sm font-semibold">Rspamd Anti-Spam & Malware Protection</h3>
					<p class="text-xs" style="color: var(--text-secondary);">
						Pick a recommended security profile or fine-tune enterprise thresholds below.
					</p>
				</div>
			</div>
			{#if panelStore.mail.rspamdStats?.connected}
				<Badge tone="ok" dot>Rspamd Milter Live (:11332)</Badge>
			{:else}
				<Badge tone="neutral">Rspamd Policy Ready</Badge>
			{/if}
		</div>

		{#if panelStore.mail.rspamdStats?.connected}
			<div class="grid grid-cols-2 gap-2.5 sm:grid-cols-5 text-xs">
				<div class="vp-card-subtle p-2.5">
					<span class="block text-[10px]" style="color: var(--text-muted);">Scanned</span>
					<strong class="font-mono text-sm">{panelStore.mail.rspamdStats.scanned}</strong>
				</div>
				<div class="vp-card-subtle p-2.5">
					<span class="block text-[10px]" style="color: var(--text-muted);">Clean (Ham)</span>
					<strong class="font-mono text-sm" style="color: var(--ok);">{panelStore.mail.rspamdStats.ham}</strong>
				</div>
				<div class="vp-card-subtle p-2.5">
					<span class="block text-[10px]" style="color: var(--text-muted);">Flagged Spam</span>
					<strong class="font-mono text-sm" style="color: var(--warn);">{panelStore.mail.rspamdStats.spam}</strong>
				</div>
				<div class="vp-card-subtle p-2.5">
					<span class="block text-[10px]" style="color: var(--text-muted);">Greylisted</span>
					<strong class="font-mono text-sm">{panelStore.mail.rspamdStats.greylisted}</strong>
				</div>
				<div class="vp-card-subtle p-2.5">
					<span class="block text-[10px]" style="color: var(--text-muted);">Rejected</span>
					<strong class="font-mono text-sm" style="color: var(--danger);">{panelStore.mail.rspamdStats.rejected}</strong>
				</div>
			</div>
		{/if}

		<div class="grid grid-cols-1 gap-3 sm:grid-cols-3">
			{#each [
				{
					id: 'standard',
					title: 'Standard (Recommended)',
					desc: 'Balanced spam filtering with low false positives (Reject: 15.0).'
				},
				{
					id: 'strict',
					title: 'Strict Enterprise',
					desc: 'Aggressive filtering + greylisting for high-target domains (Reject: 10.0).'
				},
				{
					id: 'custom',
					title: 'Custom Tuning',
					desc: 'Manually control Rspamd add-header and rejection thresholds.'
				}
			] as opt (opt.id)}
				<button
					type="button"
					onclick={() => applyPreset(opt.id as MailAntiSpamConfig['preset'])}
					class="rounded-xl border p-3.5 text-left transition-colors"
					style={preset === opt.id
						? 'background: var(--accent-soft); border-color: var(--accent);'
						: 'background: var(--bg-surface-subtle); border-color: var(--border-subtle);'}
				>
					<div class="flex items-center justify-between">
						<span class="text-xs font-semibold">{opt.title}</span>
						{#if preset === opt.id}
							<Badge tone="accent">Active</Badge>
						{/if}
					</div>
					<p class="mt-1 text-[11px] leading-snug" style="color: var(--text-secondary);">
						{opt.desc}
					</p>
				</button>
			{/each}
		</div>

		<div class="grid grid-cols-1 gap-4 sm:grid-cols-2">
			<label class="block space-y-1.5 text-xs font-medium">
				<span>Mark as Spam (Add-Header Score)</span>
				<input
					type="number"
					step="0.5"
					min="1"
					max="20"
					bind:value={addHeaderScore}
					oninput={() => (preset = 'custom')}
					class="vp-input w-full font-mono"
				/>
			</label>
			<label class="block space-y-1.5 text-xs font-medium">
				<span>Hard Reject Score</span>
				<input
					type="number"
					step="0.5"
					min="5"
					max="30"
					bind:value={rejectScore}
					oninput={() => (preset = 'custom')}
					class="vp-input w-full font-mono"
				/>
			</label>
		</div>

		<div class="space-y-2.5 border-t pt-4" style="border-color: var(--border-subtle);">
			<label class="flex items-start gap-2.5 text-xs">
				<input type="checkbox" bind:checked={greylisting} class="mt-0.5 size-4 accent-indigo-500" />
				<span>
					<strong class="block font-medium">Enable Rspamd Greylisting</strong>
					<span style="color: var(--text-secondary);">
						Temporarily defers suspicious first-time senders; stops most botnet spam immediately.
					</span>
				</span>
			</label>

			<label class="flex items-start gap-2.5 text-xs">
				<input
					type="checkbox"
					bind:checked={clamavEnabled}
					class="mt-0.5 size-4 accent-indigo-500"
				/>
				<span>
					<strong class="block font-medium">Enable ClamAV Attachment Scanner (~900 MB RAM)</strong>
					<span style="color: var(--text-secondary);">
						Optional enterprise virus scanning for attachments. Recommended on VPS with 4+ GB RAM.
					</span>
				</span>
			</label>
		</div>

		<div class="flex justify-end">
			<button type="submit" class="vp-btn vp-btn-primary">
				<Save size={14} />
				Save Anti-Spam Policy
			</button>
		</div>
	</form>

	<!-- Allowlist / Blocklist -->
	<div class="grid grid-cols-1 gap-4 lg:grid-cols-2">
		<section class="vp-card space-y-3 p-4">
			<h4 class="text-xs font-semibold tracking-wider uppercase" style="color: var(--ok);">
				Global Allowlist (Domain / CIDR)
			</h4>
			<div class="flex gap-2">
				<input
					type="text"
					bind:value={newAllow}
					placeholder="partner.com or 203.0.113.0/24"
					class="vp-input min-w-0 flex-1 font-mono text-xs"
				/>
				<button type="button" class="vp-btn vp-btn-secondary" onclick={addAllowEntry}>
					<Plus size={14} />
				</button>
			</div>
			<ul class="space-y-1.5 text-xs">
				{#each panelStore.mail.antiSpam.allowlist as item (item)}
					<li
						class="flex items-center justify-between rounded-lg px-2.5 py-1.5 font-mono"
						style="background: var(--bg-surface-subtle);"
					>
						<span>{item}</span>
						<button
							type="button"
							style="color: var(--danger);"
							aria-label="Remove {item}"
							onclick={async () => {
								const ok = await confirmStore.ask({
									title: 'Remove Anti-Spam Allowlist Entry?',
									description: 'Emails from this sender/CIDR will return to standard Rspamd spam scoring.',
									target: item,
									confirmLabel: 'Remove Entry'
								});
								if (ok) {
									panelStore.updateMailAntiSpam({
										allowlist: panelStore.mail.antiSpam.allowlist.filter((x) => x !== item)
									});
								}
							}}
						>
							<Trash2 size={13} />
						</button>
					</li>
				{/each}
			</ul>
		</section>

		<section class="vp-card space-y-3 p-4">
			<h4 class="text-xs font-semibold tracking-wider uppercase" style="color: var(--danger);">
				Global Blocklist (Domain / CIDR)
			</h4>
			<div class="flex gap-2">
				<input
					type="text"
					bind:value={newBlock}
					placeholder="spammer.xyz or 185.220.101.0/24"
					class="vp-input min-w-0 flex-1 font-mono text-xs"
				/>
				<button type="button" class="vp-btn vp-btn-secondary" onclick={addBlockEntry}>
					<Plus size={14} />
				</button>
			</div>
			<ul class="space-y-1.5 text-xs">
				{#each panelStore.mail.antiSpam.blocklist as item (item)}
					<li
						class="flex items-center justify-between rounded-lg px-2.5 py-1.5 font-mono"
						style="background: var(--bg-surface-subtle);"
					>
						<span>{item}</span>
						<button
							type="button"
							style="color: var(--danger);"
							aria-label="Remove {item}"
							onclick={async () => {
								const ok = await confirmStore.ask({
									title: 'Remove Anti-Spam Blocklist Entry?',
									description: 'Emails from this sender/CIDR will no longer be unconditionally rejected.',
									target: item,
									confirmLabel: 'Remove Entry'
								});
								if (ok) {
									panelStore.updateMailAntiSpam({
										blocklist: panelStore.mail.antiSpam.blocklist.filter((x) => x !== item)
									});
								}
							}}
						>
							<Trash2 size={13} />
						</button>
					</li>
				{/each}
			</ul>
		</section>
	</div>
</div>
