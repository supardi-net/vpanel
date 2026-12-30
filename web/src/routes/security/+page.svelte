<script lang="ts">
	import type { SecurityAuditCheck } from '#lib/api/types';
	import Badge from '#lib/components/ui/Badge.svelte';
	import Skeleton from '#lib/components/ui/Skeleton.svelte';
	import { confirmStore } from '#lib/stores/confirm.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { toastStore } from '#lib/stores/toast.svelte';
	import {
		CheckCircle2,
		Copy,
		ExternalLink,
		KeyRound,
		Lock,
		Plus,
		RefreshCw,
		ShieldAlert,
		ShieldCheck,
		Terminal,
		Trash2,
		Zap
	} from '@lucide/svelte';

	const audit = $derived(panelStore.securityAudit);
	const sec = $derived(panelStore.security);

	let categoryFilter = $state<'all' | SecurityAuditCheck['category']>('all');
	let onlyIssues = $state(false);
	let newPanelCidr = $state('');
	let targetSshPort = $state(2222);
	let sshPortBusy = $state(false);
	let sshPortReminder = $state<{ previousPort: number; newPort: number; message: string } | null>(
		null
	);

	async function handleChangeSshPort(e: SubmitEvent) {
		e.preventDefault();
		const port = Number(targetSshPort);
		if (!Number.isInteger(port) || (port !== 22 && (port < 1024 || port > 65535))) {
			toastStore.push('Invalid SSH port', {
				description: 'Choose port 22 or an unprivileged port between 1024 and 65535.',
				tone: 'danger'
			});
			return;
		}
		if (port === sec.sshPort) {
			toastStore.push(`SSH is already on port ${port}`, { tone: 'info' });
			return;
		}
		const ok = await confirmStore.ask({
			title: `Change SSH Port to ${port}? (Anti-Lockout)`,
			description:
				'vPanel will (1) open the new TCP port in UFW FIRST, (2) write /etc/ssh/sshd_config.d/99-vpanel-port.conf and validate with sshd -t (auto-reverting on error), and (3) reload ssh.socket / sshd. Your existing SSH session will NOT be disconnected, and port 22 will NOT be auto-closed until you verify login on the new port.',
			target: `SSH Port ${sec.sshPort} -> ${port}`,
			confirmLabel: `Apply Port ${port}`
		});
		if (!ok) return;

		sshPortBusy = true;
		try {
			const res = await panelStore.changeSshPort(port);
			if (res.ok) {
				sshPortReminder = {
					previousPort: res.previousPort ?? sec.sshPort,
					newPort: res.newPort ?? port,
					message: res.message
				};
			}
		} finally {
			sshPortBusy = false;
		}
	}

	async function copySshTestCmd(port: number) {
		const host = panelStore.system.ipv4 || panelStore.system.hostname || 'YOUR_SERVER_IP';
		const cmd = `ssh -p ${port} root@${host}`;
		try {
			await navigator.clipboard.writeText(cmd);
			toastStore.push('SSH test command copied', { description: cmd, tone: 'ok' });
		} catch {
			toastStore.push('Could not copy automatically', { tone: 'warn' });
		}
	}

	const categoryTabs: Array<{ id: 'all' | SecurityAuditCheck['category']; label: string }> = [
		{ id: 'all', label: 'All Checks' },
		{ id: 'os-ssh', label: 'OS & SSH' },
		{ id: 'panel-auth', label: 'Panel & Auth' },
		{ id: 'network', label: 'Network & IPS' },
		{ id: 'plugins', label: 'Active Plugins' },
		{ id: 'backup', label: 'Backup' }
	];

	const severityRank = { critical: 0, high: 1, medium: 2 };

	const visibleChecks = $derived.by(() => {
		return [...audit.checks]
			.filter((c) => (categoryFilter === 'all' ? true : c.category === categoryFilter))
			.filter((c) => (onlyIssues ? !c.passed : true))
			.sort((a, b) => {
				if (a.passed !== b.passed) return a.passed ? 1 : -1;
				return severityRank[a.severity] - severityRank[b.severity];
			});
	});

	const autoFixableRemaining = $derived(
		audit.checks.filter((c) => !c.passed && c.autoFixable).length
	);

	const scoreColor = $derived(
		audit.score >= 85 ? 'var(--ok)' : audit.score >= 65 ? 'var(--warn)' : 'var(--danger)'
	);

	function addPanelAllowCidr(event: SubmitEvent) {
		event.preventDefault();
		const clean = newPanelCidr.trim();
		if (!clean || sec.panelIpAllowlist.includes(clean)) return;
		panelStore.updateHostSecurity({
			panelIpAllowlist: [...sec.panelIpAllowlist, clean]
		});
		newPanelCidr = '';
	}

	async function removePanelAllowCidr(cidr: string) {
		const isLast = sec.panelIpAllowlist.length <= 1;
		const ok = await confirmStore.ask({
			title: 'Remove Allowed Panel CIDR?',
			description:
				'IP addresses in this range will no longer be explicitly allowlisted for Admin Control Plane access.',
			target: cidr,
			consequence: isLast
				? 'Removing the last allowlisted CIDR range may change your admin panel access policy.'
				: undefined,
			confirmLabel: 'Remove CIDR'
		});
		if (!ok) return;
		panelStore.updateHostSecurity({
			panelIpAllowlist: sec.panelIpAllowlist.filter((x) => x !== cidr)
		});
	}
</script>

<div class="space-y-6">
	<!-- Security Posture Hero -->
	<section class="vp-card p-5">
		<div class="flex flex-col justify-between gap-5 lg:flex-row lg:items-center">
			<div class="flex items-start gap-4">
				<div
					class="flex size-16 shrink-0 flex-col items-center justify-center rounded-2xl border font-mono"
					style="background: var(--bg-surface-subtle); border-color: var(--border-subtle);"
				>
					<span class="text-xl font-bold leading-none" style="color: {scoreColor};">
						{audit.grade}
					</span>
					<span class="mt-1 text-[11px] font-semibold" style="color: var(--text-secondary);">
						{audit.score}/100
					</span>
				</div>

				<div class="space-y-1.5">
					<div class="flex flex-wrap items-center gap-2">
						<h2 class="text-lg font-semibold tracking-tight">Security Center &amp; Live CIS Audit</h2>
						<Badge tone={audit.failedCount === 0 ? 'ok' : audit.criticalCount > 0 ? 'danger' : 'warn'} dot>
							{audit.failedCount === 0
								? 'Enterprise Hardened'
								: `${audit.failedCount} Issue${audit.failedCount > 1 ? 's' : ''} Found`}
						</Badge>
					</div>
					<p class="max-w-2xl text-xs leading-relaxed" style="color: var(--text-secondary);">
						Continuously audits <span class="font-mono font-medium">{panelStore.system.hostname}</span>
						and all {panelStore.activePlugins.length} active plugin(s) against CIS Linux Benchmark,
						OWASP ASVS, and supply-chain standards.
					</p>
					<div class="flex flex-wrap items-center gap-4 pt-1 font-mono text-[11px]" style="color: var(--text-muted);">
						<span>Passed: {audit.passedCount}/{audit.checks.length}</span>
						<span>Critical Gaps: {audit.criticalCount}</span>
						<span>Last Audit: {sec.lastAuditAt}</span>
					</div>
				</div>
			</div>

			<div class="flex flex-wrap items-center gap-2 shrink-0">
				<button
					type="button"
					class="vp-btn vp-btn-secondary"
					onclick={() => panelStore.runSecurityAuditScan()}
				>
					<RefreshCw size={14} />
					Re-Scan Now
				</button>
				<button
					type="button"
					class="vp-btn vp-btn-primary"
					disabled={autoFixableRemaining === 0}
					onclick={() => panelStore.applyEnterpriseSecurityBaseline()}
				>
					<Zap size={14} />
					{autoFixableRemaining > 0
						? `Apply Enterprise Baseline (${autoFixableRemaining})`
						: 'Baseline Applied'}
				</button>
			</div>
		</div>

		<!-- Posture Progress Bar -->
		<div class="mt-4 h-2 overflow-hidden rounded-full" style="background: var(--bg-surface-subtle);">
			<div
				class="h-full rounded-full transition-all duration-300"
				style="width: {audit.score}%; background: {scoreColor};"
			></div>
		</div>
	</section>

	<!-- Live Audit Findings Section -->
	<section class="space-y-3">
		<div class="flex flex-col justify-between gap-3 sm:flex-row sm:items-center">
			<div class="flex flex-wrap items-center gap-1.5">
				{#each categoryTabs as tab (tab.id)}
					<button
						type="button"
						class="rounded-full border px-3 py-1 text-xs font-medium transition-colors"
						style={categoryFilter === tab.id
							? 'background: var(--accent-soft); color: var(--accent); border-color: var(--accent-border);'
							: 'background: var(--bg-surface); color: var(--text-secondary); border-color: var(--border-subtle);'}
						onclick={() => (categoryFilter = tab.id)}
					>
						{tab.label}
					</button>
				{/each}
			</div>

			<label class="inline-flex items-center gap-2 text-xs font-medium cursor-pointer self-start sm:self-auto">
				<input type="checkbox" class="size-4 accent-indigo-500" bind:checked={onlyIssues} />
				<span>Show issues only ({audit.failedCount})</span>
			</label>
		</div>

		{#if panelStore.isSectionLoading('security')}
			<div class="space-y-2.5" aria-busy="true" data-testid="security-checks-skeleton">
				{#each [1, 2, 3, 4] as row (row)}
					<div class="vp-card flex items-center justify-between gap-4 p-4">
						<div class="flex-1 space-y-2">
							<Skeleton class="h-4 w-56" />
							<Skeleton class="h-3 w-80 max-w-full" />
						</div>
						<Skeleton class="h-8 w-28 rounded-lg" />
					</div>
				{/each}
			</div>
		{:else if visibleChecks.length === 0}
			<div class="vp-card flex flex-col items-center justify-center p-10 text-center">
				<ShieldCheck size={28} style="color: var(--ok);" />
				<p class="mt-3 text-sm font-semibold">All checks in this category passed!</p>
				<p class="mt-1 text-xs" style="color: var(--text-secondary);">
					Your server matches the recommended industry security baseline.
				</p>
			</div>
		{:else}
			<div class="space-y-2.5">
				{#each visibleChecks as item (item.id)}
					<article
						class="vp-card p-4 flex flex-col justify-between gap-4 sm:flex-row sm:items-center"
						style={!item.passed && item.severity === 'critical'
							? 'border-color: color-mix(in srgb, var(--danger) 40%, var(--border-subtle));'
							: ''}
					>
						<div class="flex items-start gap-3">
							<div class="mt-0.5 shrink-0">
								{#if item.passed}
									<CheckCircle2 size={18} style="color: var(--ok);" />
								{:else}
									<ShieldAlert
										size={18}
										style="color: {item.severity === 'critical' ? 'var(--danger)' : 'var(--warn)'};"
									/>
								{/if}
							</div>

							<div class="space-y-1">
								<div class="flex flex-wrap items-center gap-2">
									<h3 class="text-sm font-semibold">{item.title}</h3>
									<span
										class="rounded px-1.5 py-0.5 font-mono text-[10px] font-medium"
										style="background: var(--bg-surface-subtle); color: var(--text-secondary);"
									>
										{item.standard}
									</span>
									{#if item.passed}
										<Badge tone="ok">Passed</Badge>
									{:else}
										<Badge
											tone={item.severity === 'critical'
												? 'danger'
												: item.severity === 'high'
													? 'warn'
													: 'neutral'}
										>
											{item.severity.toUpperCase()}
										</Badge>
									{/if}
								</div>
								<p class="text-xs leading-relaxed" style="color: var(--text-secondary);">
									{item.description}
								</p>
							</div>
						</div>

						<div class="flex shrink-0 items-center gap-2 self-end sm:self-center">
							{#if !item.passed}
								{#if item.autoFixable}
									<button
										type="button"
										class="vp-btn vp-btn-primary text-xs"
										onclick={() => panelStore.applySecurityFix(item.id)}
									>
										<Zap size={13} />
										{item.fixLabel ?? 'Fix Now'}
									</button>
								{/if}
								{#if item.fixHref}
									<a href={item.fixHref} class="vp-btn vp-btn-secondary text-xs">
										<span>{item.autoFixable ? 'Inspect' : item.fixLabel ?? 'Configure'}</span>
										<ExternalLink size={12} />
									</a>
								{/if}
							{:else if item.fixHref}
								<a href={item.fixHref} class="vp-btn vp-btn-ghost text-xs">
									<span>Review</span>
									<ExternalLink size={12} />
								</a>
							{/if}
						</div>
					</article>
				{/each}
			</div>
		{/if}
	</section>

	<!-- Direct Host & Panel Hardening Controls -->
	<div class="grid gap-6 lg:grid-cols-2">
		<!-- SSH & OS Hardening -->
		<section class="vp-card p-5 space-y-4">
			<div class="flex items-center gap-2">
				<KeyRound size={16} style="color: var(--accent);" />
				<div>
					<h3 class="text-sm font-semibold">SSH &amp; Linux OS Hardening</h3>
					<p class="text-xs" style="color: var(--text-secondary);">
						Direct CIS Benchmark controls for <code class="font-mono">/etc/ssh/sshd_config</code> &amp; kernel.
					</p>
				</div>
			</div>

			<div class="space-y-3">
				<!-- Anti-Lockout SSH Port Hardening -->
				<div
					id="ssh-port-hardening"
					class="rounded-xl border p-3.5 space-y-3"
					style="border-color: {sec.sshPort === 22
						? 'color-mix(in srgb, var(--warn) 45%, var(--border-subtle))'
						: 'var(--border-subtle)'}; background: var(--bg-surface-subtle);"
				>
					<div class="flex flex-wrap items-start justify-between gap-2">
						<div>
							<div class="flex flex-wrap items-center gap-2">
								<p class="text-xs font-semibold">SSH Listening Port (Anti-Lockout)</p>
								{#if sec.sshPort === 22}
									<Badge tone="warn">Port 22 · High Bot Noise</Badge>
								{:else}
									<Badge tone="ok">Custom Port {sec.sshPort}</Badge>
								{/if}
							</div>
							<p class="mt-0.5 text-[11px]" style="color: var(--text-secondary);">
								Opens UFW first, validates <code class="font-mono">sshd -t</code> with auto-revert, and reloads <code class="font-mono">ssh.socket</code> / <code class="font-mono">sshd</code>.
							</p>
						</div>
					</div>

					<form class="flex flex-wrap items-center gap-2" onsubmit={handleChangeSshPort}>
						<input
							type="number"
							min="22"
							max="65535"
							aria-label="New SSH Port"
							class="vp-input w-28 font-mono text-xs"
							bind:value={targetSshPort}
						/>
						<button
							type="submit"
							class="vp-btn vp-btn-primary text-xs"
							disabled={sshPortBusy}
						>
							<Terminal size={13} />
							{sshPortBusy ? 'Applying...' : 'Change SSH Port'}
						</button>
					</form>

					{#if sshPortReminder}
						<div
							class="rounded-lg border p-2.5 space-y-1.5 text-[11px]"
							style="background: var(--ok-soft); border-color: transparent; color: var(--ok);"
						>
							<p class="font-semibold">
								SSH port updated ({sshPortReminder.previousPort} -&gt; {sshPortReminder.newPort}). Test in a NEW terminal before closing port {sshPortReminder.previousPort}:
							</p>
							<div class="flex items-center gap-2">
								<code
									class="flex-1 truncate rounded px-2 py-1 font-mono text-[11px]"
									style="background: var(--bg-surface); color: var(--text-primary);"
								>
									ssh -p {sshPortReminder.newPort} root@{panelStore.system.ipv4 || panelStore.system.hostname}
								</code>
								<button
									type="button"
									class="vp-btn vp-btn-secondary shrink-0 px-2 py-1 text-[11px]"
									onclick={() => void copySshTestCmd(sshPortReminder!.newPort)}
								>
									<Copy size={12} />
									Copy
								</button>
							</div>
						</div>
					{/if}
				</div>

				<div
					class="flex items-center justify-between gap-4 rounded-xl border p-3.5"
					style="border-color: var(--border-subtle); background: var(--bg-surface-subtle);"
				>
					<div>
						<p class="text-xs font-semibold">SSH Key-Only Authentication</p>
						<p class="mt-0.5 text-[11px]" style="color: var(--text-secondary);">
							Disables password logins ({panelStore.sshKeys.length} SSH key(s) registered).
						</p>
					</div>
					<button
						type="button"
						class="vp-btn vp-btn-secondary shrink-0 text-xs"
						onclick={() =>
							panelStore.updateHostSecurity({
								sshPasswordAuthDisabled: !sec.sshPasswordAuthDisabled
							})}
					>
						{sec.sshPasswordAuthDisabled ? 'Key-Only (Safe)' : 'Password Allowed'}
					</button>
				</div>

				<div
					class="flex items-center justify-between gap-4 rounded-xl border p-3.5"
					style="border-color: var(--border-subtle); background: var(--bg-surface-subtle);"
				>
					<div>
						<p class="text-xs font-semibold">Disable Direct Root SSH Login</p>
						<p class="mt-0.5 text-[11px]" style="color: var(--text-secondary);">
							Sets <code class="font-mono">PermitRootLogin no</code>.
						</p>
					</div>
					<button
						type="button"
						class="vp-btn vp-btn-secondary shrink-0 text-xs"
						onclick={() =>
							panelStore.updateHostSecurity({
								sshRootLoginDisabled: !sec.sshRootLoginDisabled
							})}
					>
						{sec.sshRootLoginDisabled ? 'Blocked (Safe)' : 'Allowed'}
					</button>
				</div>

				<div
					class="flex items-center justify-between gap-4 rounded-xl border p-3.5"
					style="border-color: var(--border-subtle); background: var(--bg-surface-subtle);"
				>
					<div>
						<p class="text-xs font-semibold">Automatic OS CVE Security Patches</p>
						<p class="mt-0.5 text-[11px]" style="color: var(--text-secondary);">
							Applies security-only kernel/OpenSSL patches via <code class="font-mono">unattended-upgrades</code>.
						</p>
					</div>
					<button
						type="button"
						class="vp-btn vp-btn-secondary shrink-0 text-xs"
						onclick={() =>
							panelStore.updateHostSecurity({
								unattendedSecurityUpdates: !sec.unattendedSecurityUpdates
							})}
					>
						{sec.unattendedSecurityUpdates ? 'Enabled' : 'Disabled'}
					</button>
				</div>

				<div
					class="flex items-center justify-between gap-4 rounded-xl border p-3.5"
					style="border-color: var(--border-subtle); background: var(--bg-surface-subtle);"
				>
					<div>
						<p class="text-xs font-semibold">Kernel sysctl Network Hardening</p>
						<p class="mt-0.5 text-[11px]" style="color: var(--text-secondary);">
							SYN cookies, reverse path filtering, ASLR, no ICMP redirects.
						</p>
					</div>
					<button
						type="button"
						class="vp-btn vp-btn-secondary shrink-0 text-xs"
						onclick={() =>
							panelStore.updateHostSecurity({
								kernelSysctlHardened: !sec.kernelSysctlHardened
							})}
					>
						{sec.kernelSysctlHardened ? 'Hardened' : 'Default'}
					</button>
				</div>
			</div>
		</section>

		<!-- Panel Access & Zero-Trust Controls -->
		<section class="vp-card p-5 space-y-4">
			<div class="flex items-center gap-2">
				<Lock size={16} style="color: var(--accent);" />
				<div>
					<h3 class="text-sm font-semibold">vPanel Control Plane Security</h3>
					<p class="text-xs" style="color: var(--text-secondary);">
						Protect administrative panel access against credential theft &amp; scanning.
					</p>
				</div>
			</div>

			<div class="space-y-3">
				<div
					class="flex items-center justify-between gap-4 rounded-xl border p-3.5"
					style="border-color: var(--border-subtle); background: var(--bg-surface-subtle);"
				>
					<div>
						<p class="text-xs font-semibold">Require 2FA / WebAuthn Passkey</p>
						<p class="mt-0.5 text-[11px]" style="color: var(--text-secondary);">
							Mandatory second factor for all panel users on next login.
						</p>
					</div>
					<button
						type="button"
						class="vp-btn vp-btn-secondary shrink-0 text-xs"
						onclick={() =>
							panelStore.updateHostSecurity({
								panelTwoFactorRequired: !sec.panelTwoFactorRequired
							})}
					>
						{sec.panelTwoFactorRequired ? 'Enforced' : 'Optional'}
					</button>
				</div>

				<div
					class="flex items-center justify-between gap-4 rounded-xl border p-3.5"
					style="border-color: var(--border-subtle); background: var(--bg-surface-subtle);"
				>
					<div>
						<p class="text-xs font-semibold">Admin Session Idle Timeout</p>
						<p class="mt-0.5 text-[11px]" style="color: var(--text-secondary);">
							Automatically sign out inactive browser sessions.
						</p>
					</div>
					<select
						aria-label="Admin session timeout"
						class="vp-input w-28 font-mono text-xs"
						value={sec.panelSessionTimeoutMins}
						onchange={(e) =>
							panelStore.updateHostSecurity({
								panelSessionTimeoutMins: Number((e.currentTarget as HTMLSelectElement).value)
							})}
					>
						<option value={15}>15 mins</option>
						<option value={30}>30 mins</option>
						<option value={60}>60 mins</option>
						<option value={240}>4 hours</option>
					</select>
				</div>

				<!-- Panel IP Allowlist -->
				<div
					class="rounded-xl border p-3.5 space-y-3"
					style="border-color: var(--border-subtle); background: var(--bg-surface-subtle);"
				>
					<div>
						<p class="text-xs font-semibold">Panel IP / VPN Allowlist (Optional Zero-Trust)</p>
						<p class="mt-0.5 text-[11px]" style="color: var(--text-secondary);">
							Restrict panel UI to your office IP or WireGuard/Tailscale subnet (e.g. <code class="font-mono">100.64.0.0/10</code>). Leave empty for any HTTPS client.
						</p>
					</div>

					<form class="flex gap-2" onsubmit={addPanelAllowCidr}>
						<input
							type="text"
							class="vp-input flex-1 font-mono text-xs"
							aria-label="Panel allowed CIDR"
							placeholder="100.64.0.0/10 or 198.51.100.10/32"
							bind:value={newPanelCidr}
						/>
						<button type="submit" class="vp-btn vp-btn-secondary shrink-0 text-xs">
							<Plus size={13} />
							Add
						</button>
					</form>

					{#if sec.panelIpAllowlist.length > 0}
						<div class="flex flex-wrap gap-1.5">
							{#each sec.panelIpAllowlist as cidr (cidr)}
								<span
									class="inline-flex items-center gap-1.5 rounded-full border px-2.5 py-1 font-mono text-[11px]"
									style="background: var(--bg-surface); border-color: var(--border-subtle);"
								>
									{cidr}
									<button
										type="button"
										aria-label={`Remove ${cidr}`}
										onclick={() => removePanelAllowCidr(cidr)}
									>
										<Trash2 size={11} style="color: var(--danger);" />
									</button>
								</span>
							{/each}
						</div>
					{/if}
				</div>
			</div>
		</section>
	</div>
</div>
