<script lang="ts">
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import {
		addLiveDnsRecord,
		changeLiveMailMailboxPassword,
		createLiveMailboxSieveRule,
		deleteLiveMailboxSieveRule,
		fetchLiveMailHealth,
		fetchLiveMailboxSieve,
		saveLiveMailboxAutoResponder,
		toggleLiveMailAlias,
		updateLiveMailMailboxQuota,
		type LiveMailHealth,
		type LiveMailSieveRule
	} from '#lib/api/client';
	import type { DnsRecord } from '#lib/api/types';
	import Badge from '#lib/components/ui/Badge.svelte';
	import Modal from '#lib/components/ui/Modal.svelte';
	import { t } from '#lib/i18n/index.svelte';
	import { confirmStore } from '#lib/stores/confirm.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { toastStore } from '#lib/stores/toast.svelte';
	import {
		ArrowLeft,
		Calendar,
		CheckCircle2,
		Copy,
		Download,
		ExternalLink,
		Eye,
		EyeOff,
		Filter,
		Forward,
		Globe,
		KeyRound,
		Mail,
		Plus,
		Power,
		RefreshCw,
		Save,
		ShieldCheck,
		SlidersHorizontal,
		Trash2,
		Zap
	} from '@lucide/svelte';

	const domainParam = $derived(decodeURIComponent(page.params.domain ?? ''));
	const mailDomain = $derived(
		panelStore.mail.domains.find((d) => d.domain === domainParam) ?? null
	);

	let activeTab = $state<'mailboxes' | 'aliases' | 'dns' | 'policy'>('mailboxes');

	$effect(() => {
		const tabQuery = page.url.searchParams.get('tab');
		if (
			tabQuery === 'mailboxes' ||
			tabQuery === 'aliases' ||
			tabQuery === 'dns' ||
			tabQuery === 'policy'
		) {
			activeTab = tabQuery;
		}
	});

	const mailboxes = $derived(
		panelStore.mail.mailboxes.filter((m) => m.domain === domainParam)
	);
	const aliases = $derived(
		panelStore.mail.aliases.filter((a) => a.domain === domainParam)
	);

	// Modals
	let addMailboxOpen = $state(false);
	let addAliasOpen = $state(false);
	let clientSetupEmail = $state<string | null>(null);
	let createdMailboxCreds = $state<{
		address: string;
		generatedPassword?: string | null;
		recoveryKey?: string | null;
	} | null>(null);

	// Change Password & Edit Quota Modals
	let changePassTarget = $state<{ id: string; address: string } | null>(null);
	let newMailboxPassword = $state('');
	let generatedNewPassword = $state<string | null>(null);
	let changingPass = $state(false);
	let editQuotaTarget = $state<{ id: string; address: string; quotaGb: number } | null>(null);
	let editQuotaGb = $state(5);
	let savingQuota = $state(false);

	// Out-of-Office Auto-Responder & Sieve Filter Rules Modal
	let sieveTarget = $state<{ id: string; address: string } | null>(null);
	let loadingSieve = $state(false);
	let oooEnabled = $state(false);
	let oooSubject = $state('Out of Office');
	let oooBody = $state('Thank you for your email. I am currently away and will respond when I return.');
	let oooStart = $state('');
	let oooEnd = $state('');
	let sieveRules = $state<LiveMailSieveRule[]>([]);
	let sievePreview = $state('');
	let savingOoo = $state(false);
	let newRuleName = $state('');
	let newRuleField = $state<LiveMailSieveRule['matchField']>('subject');
	let newRuleValue = $state('');
	let newRuleAction = $state<LiveMailSieveRule['action']>('move');
	let newRuleTarget = $state('Archive');

	async function openSieveModal(mb: { id: string; address: string }) {
		sieveTarget = mb;
		sieveRules = [];
		sievePreview = '';
		if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null) {
			loadingSieve = true;
			const res = await fetchLiveMailboxSieve(
				panelStore.liveApiBase,
				mb.id,
				panelStore.liveNodeId()
			);
			loadingSieve = false;
			if (res.ok && res.autoResponder) {
				oooEnabled = res.autoResponder.enabled;
				oooSubject = res.autoResponder.subject;
				oooBody = res.autoResponder.body;
				oooStart = res.autoResponder.startDate ?? '';
				oooEnd = res.autoResponder.endDate ?? '';
				sieveRules = res.rules;
				sievePreview = res.sieveScript;
			}
			return;
		}
		oooEnabled = false;
		oooSubject = 'Out of Office';
		oooBody = 'Thank you for your email. I am currently away.';
		sievePreview = '# Managed by vPanel Mail Server Suite (.dovecot.sieve)\n';
	}

	async function handleSaveAutoResponder(e: SubmitEvent) {
		e.preventDefault();
		if (!sieveTarget) return;
		if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null) {
			savingOoo = true;
			const res = await saveLiveMailboxAutoResponder(
				panelStore.liveApiBase,
				sieveTarget.id,
				{
					enabled: oooEnabled,
					subject: oooSubject,
					body: oooBody,
					startDate: oooStart || undefined,
					endDate: oooEnd || undefined
				},
				panelStore.liveNodeId()
			);
			savingOoo = false;
			if (!res.ok) {
				toastStore.push('Failed saving auto-responder', { description: res.message, tone: 'danger' });
				return;
			}
			if (res.sieveScript !== undefined) sievePreview = res.sieveScript;
			toastStore.push(res.message, { tone: 'ok' });
			return;
		}
		toastStore.push(`Saved Out-of-Office for ${sieveTarget.address}`, { tone: 'ok' });
	}

	async function handleAddSieveRule(e: SubmitEvent) {
		e.preventDefault();
		if (!sieveTarget || !newRuleName.trim() || !newRuleValue.trim()) return;
		if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null) {
			const res = await createLiveMailboxSieveRule(
				panelStore.liveApiBase,
				sieveTarget.id,
				{
					name: newRuleName.trim(),
					matchField: newRuleField,
					matchValue: newRuleValue.trim(),
					action: newRuleAction,
					target: newRuleTarget.trim() || undefined
				},
				panelStore.liveNodeId()
			);
			if (!res.ok) {
				toastStore.push('Sieve rule failed', { description: res.message, tone: 'danger' });
				return;
			}
			if (res.rule) sieveRules = [...sieveRules, res.rule];
			if (res.sieveScript !== undefined) sievePreview = res.sieveScript;
			newRuleName = '';
			newRuleValue = '';
			toastStore.push(res.message, { tone: 'ok' });
			return;
		}
		sieveRules = [
			...sieveRules,
			{
				id: `sv-${Date.now()}`,
				mailbox: sieveTarget.address,
				name: newRuleName.trim(),
				enabled: true,
				matchField: newRuleField,
				matchValue: newRuleValue.trim(),
				action: newRuleAction,
				target: newRuleTarget.trim()
			}
		];
		newRuleName = '';
		newRuleValue = '';
		toastStore.push('Added Sieve filter rule', { tone: 'ok' });
	}

	async function handleDeleteSieveRule(ruleId: string) {
		if (!sieveTarget) return;
		if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null) {
			const res = await deleteLiveMailboxSieveRule(
				panelStore.liveApiBase,
				sieveTarget.id,
				ruleId,
				panelStore.liveNodeId()
			);
			if (res.ok) {
				sieveRules = sieveRules.filter((r) => r.id !== ruleId);
				if (res.sieveScript !== undefined) sievePreview = res.sieveScript;
				toastStore.push('Removed Sieve filter rule', { tone: 'info' });
			}
			return;
		}
		sieveRules = sieveRules.filter((r) => r.id !== ruleId);
	}

	function openChangePassword(mb: { id: string; address: string }) {
		changePassTarget = mb;
		newMailboxPassword = '';
		generatedNewPassword = null;
	}

	function generateModalPass() {
		const chars = 'ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz23456789!@#$%';
		newMailboxPassword = Array.from(
			{ length: 18 },
			() => chars[Math.floor(Math.random() * chars.length)]
		).join('');
	}

	async function handleChangePassword(e: SubmitEvent) {
		e.preventDefault();
		if (!changePassTarget) return;
		const pw = newMailboxPassword.trim();
		if (pw && pw.length < 8) {
			toastStore.push('Password too short', {
				description: 'Use at least 8 characters or leave blank to auto-generate.',
				tone: 'warn'
			});
			return;
		}
		if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null) {
			changingPass = true;
			const res = await changeLiveMailMailboxPassword(
				panelStore.liveApiBase,
				changePassTarget.id,
				pw || undefined,
				panelStore.liveNodeId()
			);
			changingPass = false;
			if (!res.ok) {
				toastStore.push('Password update failed', { description: res.message, tone: 'danger' });
				return;
			}
			if (res.generatedPassword) {
				generatedNewPassword = res.generatedPassword;
				toastStore.push(`Password rotated for ${changePassTarget.address}`, {
					description: 'Copy the one-time password below — it is never shown again.',
					tone: 'ok'
				});
			} else {
				toastStore.push(`Password updated for ${changePassTarget.address}`, {
					description: res.message,
					tone: 'ok'
				});
				changePassTarget = null;
			}
			return;
		}
		// Mock mode
		const out = pw || 'MockPass!2026#Mail';
		if (!pw) {
			generatedNewPassword = out;
		} else {
			changePassTarget = null;
		}
		toastStore.push(`Password updated for ${changePassTarget?.address ?? 'mailbox'}`, {
			description: 'Argon2id hash updated in Dovecot virtual users.',
			tone: 'ok'
		});
	}

	async function handleSaveQuota(e: SubmitEvent) {
		e.preventDefault();
		if (!editQuotaTarget) return;
		const q = Math.min(500, Math.max(1, Number(editQuotaGb) || 5));
		if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null) {
			savingQuota = true;
			const res = await updateLiveMailMailboxQuota(
				panelStore.liveApiBase,
				editQuotaTarget.id,
				q,
				panelStore.liveNodeId()
			);
			savingQuota = false;
			if (!res.ok) {
				toastStore.push('Quota update failed', { description: res.message, tone: 'danger' });
				return;
			}
			await panelStore.refreshLiveServer(panelStore.activeServerId);
			toastStore.push(res.message, { tone: 'ok' });
			editQuotaTarget = null;
			return;
		}
		const target = panelStore.mail.mailboxes.find((m) => m.id === editQuotaTarget?.id);
		if (target) target.quotaGb = q;
		toastStore.push(`Updated quota for ${editQuotaTarget.address} to ${q} GB`, { tone: 'ok' });
		editQuotaTarget = null;
	}

	async function handleToggleAlias(alId: string, source: string) {
		if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null) {
			const ok = await toggleLiveMailAlias(
				panelStore.liveApiBase,
				alId,
				panelStore.liveNodeId()
			);
			if (ok) {
				await panelStore.refreshLiveServer(panelStore.activeServerId);
				toastStore.push(`Toggled alias ${source}`, { tone: 'ok' });
			}
			return;
		}
		const found = panelStore.mail.aliases.find((a) => a.id === alId);
		if (found) {
			found.enabled = !found.enabled;
			toastStore.push(`Alias ${source} ${found.enabled ? 'enabled' : 'paused'}`, { tone: 'info' });
		}
	}

	// Mailbox form (auto-scoped to current domain!)
	let mbLocalPart = $state('');
	let mbPassword = $state('');
	let showMbPassword = $state(false);
	let showNewMailboxPassword = $state(false);
	let mbQuotaGb = $state(5);

	// Alias form (auto-scoped to current domain!)
	let alLocalPart = $state('');
	let alDestination = $state('');

	// Domain Policy form
	let policyQuotaGb = $state(5);
	let policyMaxMailboxes = $state(25);
	let policyRateLimit = $state(150);
	let policyCatchAll = $state(false);

	$effect(() => {
		if (mailDomain) {
			policyQuotaGb = mailDomain.defaultQuotaGb;
			policyMaxMailboxes = mailDomain.maxMailboxes;
			policyRateLimit = mailDomain.rateLimitPerHour;
			policyCatchAll = mailDomain.catchAll;
		}
	});

	const dnsPassedCount = $derived.by(() => {
		if (!mailDomain) return 0;
		const v = mailDomain.dnsVerified;
		return [v.mx, v.spf, v.dkim, v.dmarc].filter(Boolean).length;
	});

	// --- Mail <-> DNS Plugin Auto-Connection & Cloudflare/BIND Export ---
	const dnsPluginActive = $derived(panelStore.activePlugins.some((p) => p.id === 'powerdns'));
	const matchedDnsZone = $derived(
		mailDomain
			? (panelStore.powerdns.zones.find(
					(z) => z.domain.toLowerCase() === mailDomain.domain.toLowerCase()
				) ?? null)
			: null
	);
	let syncingToDns = $state(false);
	let mailHealth = $state<LiveMailHealth | null>(null);
	let checkingCaldav = $state(false);

	async function refreshCaldavHealth() {
		if (panelStore.backendMode !== 'live' || panelStore.liveApiBase === null) return;
		checkingCaldav = true;
		try {
			mailHealth = await fetchLiveMailHealth(panelStore.liveApiBase, panelStore.liveNodeId());
		} finally {
			checkingCaldav = false;
		}
	}

	$effect(() => {
		if (activeTab === 'dns') {
			if (dnsPluginActive) {
				void panelStore.ensurePluginData('powerdns');
			}
			if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null) {
				void refreshCaldavHealth();
			}
		}
	});

	interface MailDnsSpec {
		label: string;
		dnsType: DnsRecord['type'];
		host: string;
		value: string;
		dnsValue: string;
		priority?: number;
		required: boolean;
		ok: boolean;
		help: string;
		inLocalDns: boolean;
	}

	function quoteBindTxt(val: string): string {
		const clean = val.replace(/"/g, '\\"');
		if (clean.length <= 250) return `"${clean}"`;
		const chunks: string[] = [];
		for (let i = 0; i < clean.length; i += 250) {
			chunks.push(`"${clean.slice(i, i + 250)}"`);
		}
		return `( ${chunks.join(' ')} )`;
	}

	function hasDnsRecord(
		zoneRecords: DnsRecord[],
		type: DnsRecord['type'],
		host: string,
		valueSnippet: string
	): boolean {
		const normHost = host.toLowerCase();
		const normVal = valueSnippet.toLowerCase().replace(/^"|"$/g, '').replace(/\.$/, '');
		return zoneRecords.some((r) => {
			if (r.type !== type) return false;
			const rName = r.name.toLowerCase();
			if (rName !== normHost && !(normHost === '@' && rName === mailDomain?.domain.toLowerCase())) {
				return false;
			}
			const rVal = r.content.toLowerCase().replace(/^"|"$/g, '').replace(/\.$/, '');
			return rVal === normVal || rVal.includes(normVal.slice(0, 32));
		});
	}

	const primaryMailHost = $derived.by(() => {
		if (!mailDomain) return '';
		const sysHost = (panelStore.system.hostname ?? '').trim().toLowerCase().replace(/\.$/, '');
		const isPublicMailSysHost =
			sysHost.startsWith('mail.') &&
			sysHost.split('.').length >= 3 &&
			!sysHost.endsWith('.local') &&
			!sysHost.endsWith('.localhost') &&
			!sysHost.endsWith('.internal') &&
			!sysHost.endsWith('.lan');
		const firstDomain = panelStore.mail.domains[0]?.domain?.trim().toLowerCase();
		return isPublicMailSysHost
			? sysHost
			: firstDomain
				? `mail.${firstDomain}`
				: `mail.${mailDomain.domain}`;
	});

	const isPrimaryMailDomain = $derived(
		Boolean(mailDomain && primaryMailHost === `mail.${mailDomain.domain.toLowerCase()}`)
	);

	const mailDnsRecords = $derived.by((): MailDnsSpec[] => {
		if (!mailDomain) return [];
		const ipv4 = panelStore.system.ipv4 || '127.0.0.1';
		const zoneRecs = matchedDnsZone?.records ?? [];
		const mxTarget = primaryMailHost;
		const spfVal = `v=spf1 mx ip4:${ipv4} -all`;
		const dkimHost = `${mailDomain.dkimSelector}._domainkey`;
		const dkimVal = mailDomain.dkimPublicKey;
		const dmarcVal = `v=DMARC1; p=quarantine; rua=mailto:postmaster@${mailDomain.domain}`;
		const mtaStsVal = `v=STSv1; id=${mailDomain.mtaStsId ?? '2026122901'}`;
		const tlsRptVal = `v=TLSRPTv1; rua=mailto:postmaster@${mailDomain.domain}`;

		const records: MailDnsSpec[] = [
			{
				label: 'MX',
				dnsType: 'MX',
				host: '@',
				value: `10 ${mxTarget}`,
				dnsValue: mxTarget,
				priority: 10,
				required: true,
				ok: mailDomain.dnsVerified.mx,
				help: isPrimaryMailDomain
					? 'Routes incoming emails for your domain to this VPS.'
					: `Routes incoming emails via primary TLS-verified mail server (${mxTarget}) — zero TLS cert warnings for multi-domain hosting.`,
				inLocalDns: hasDnsRecord(zoneRecs, 'MX', '@', mxTarget)
			}
		];

		if (isPrimaryMailDomain) {
			records.push({
				label: 'A',
				dnsType: 'A',
				host: 'mail',
				value: ipv4,
				dnsValue: ipv4,
				required: true,
				ok: mailDomain.dnsVerified.mx,
				help: 'Points primary mail hostname to this server IPv4 address.',
				inLocalDns: hasDnsRecord(zoneRecs, 'A', 'mail', ipv4)
			});
		}

		records.push({
			label: 'TXT (SPF)',
			dnsType: 'TXT',
			host: '@',
			value: spfVal,
			dnsValue: spfVal,
			required: true,
			ok: mailDomain.dnsVerified.spf,
			help: 'Authorizes only this server IP to send email for this domain.',
			inLocalDns: hasDnsRecord(zoneRecs, 'TXT', '@', 'v=spf1')
		});

		if (isPrimaryMailDomain) {
			records.push({
				label: 'TXT (SPF HELO)',
				dnsType: 'TXT',
				host: 'mail',
				value: 'v=spf1 a -all',
				dnsValue: 'v=spf1 a -all',
				required: true,
				ok: mailDomain.dnsVerified.spf,
				help: `Publishes an SPF record for the SMTP HELO/EHLO hostname (${mxTarget}) to eliminate SPF_HELO_NONE.`,
				inLocalDns: hasDnsRecord(zoneRecs, 'TXT', 'mail', 'v=spf1')
			});
		}

		records.push(
			{
				label: 'TXT (DKIM)',
				dnsType: 'TXT',
				host: dkimHost,
				value: dkimVal,
				dnsValue: dkimVal,
				required: true,
				ok: mailDomain.dnsVerified.dkim,
				help: 'Cryptographically signs every outgoing email to prevent spoofing.',
				inLocalDns: hasDnsRecord(zoneRecs, 'TXT', dkimHost, 'v=DKIM1')
			},
			{
				label: 'TXT (DMARC)',
				dnsType: 'TXT',
				host: '_dmarc',
				value: dmarcVal,
				dnsValue: dmarcVal,
				required: true,
				ok: mailDomain.dnsVerified.dmarc,
				help: 'Tells Gmail/Outlook to quarantine spoofed emails failing SPF/DKIM.',
				inLocalDns: hasDnsRecord(zoneRecs, 'TXT', '_dmarc', 'v=DMARC1')
			},
			{
				label: 'TXT (MTA-STS · RFC 8461)',
				dnsType: 'TXT',
				host: '_mta-sts',
				value: mtaStsVal,
				dnsValue: mtaStsVal,
				required: false,
				ok: panelStore.mail.smtp.mtaStsEnabled,
				help: `Pairs with https://mta-sts.${mailDomain.domain}/.well-known/mta-sts.txt to enforce TLS against MITM downgrade.`,
				inLocalDns: hasDnsRecord(zoneRecs, 'TXT', '_mta-sts', 'v=STSv1')
			},
			{
				label: 'TXT (TLS-RPT · RFC 8460)',
				dnsType: 'TXT',
				host: '_smtp._tls',
				value: tlsRptVal,
				dnsValue: tlsRptVal,
				required: false,
				ok: panelStore.mail.smtp.mtaStsEnabled,
				help: 'Receives daily JSON TLS delivery failure reports from remote mail providers.',
				inLocalDns: hasDnsRecord(zoneRecs, 'TXT', '_smtp._tls', 'v=TLSRPTv1')
			},
			{
				label: 'SRV (IMAPS Auto-Discovery · RFC 6186)',
				dnsType: 'SRV',
				host: '_imaps._tcp',
				value: `0 1 993 ${mxTarget}.`,
				dnsValue: `0 1 993 ${mxTarget}.`,
				priority: 0,
				required: false,
				ok: hasDnsRecord(zoneRecs, 'SRV', '_imaps._tcp', mxTarget),
				help: `Auto-configures IMAPS (port 993 SSL/TLS via ${mxTarget}) in Hyperbox, Thunderbird, Apple Mail, and K-9 Mail.`,
				inLocalDns: hasDnsRecord(zoneRecs, 'SRV', '_imaps._tcp', mxTarget)
			},
			{
				label: 'SRV (SMTPS Auto-Discovery · RFC 6186)',
				dnsType: 'SRV',
				host: '_submissions._tcp',
				value: `0 1 465 ${mxTarget}.`,
				dnsValue: `0 1 465 ${mxTarget}.`,
				priority: 0,
				required: false,
				ok: hasDnsRecord(zoneRecs, 'SRV', '_submissions._tcp', mxTarget),
				help: `Auto-configures SMTPS (port 465 SSL/TLS via ${mxTarget}) in Hyperbox, Thunderbird, Apple Mail, and K-9 Mail.`,
				inLocalDns: hasDnsRecord(zoneRecs, 'SRV', '_submissions._tcp', mxTarget)
			},
			{
				label: 'SRV (Submission Auto-Discovery · RFC 6186)',
				dnsType: 'SRV',
				host: '_submission._tcp',
				value: `0 1 587 ${mxTarget}.`,
				dnsValue: `0 1 587 ${mxTarget}.`,
				priority: 0,
				required: false,
				ok: hasDnsRecord(zoneRecs, 'SRV', '_submission._tcp', mxTarget),
				help: `Auto-configures SMTP Submission (port 587 STARTTLS via ${mxTarget}) for mail clients.`,
				inLocalDns: hasDnsRecord(zoneRecs, 'SRV', '_submission._tcp', mxTarget)
			},
			{
				label: 'A (Autoconfig · Mozilla/Hyperbox)',
				dnsType: 'A',
				host: 'autoconfig',
				value: ipv4,
				dnsValue: ipv4,
				required: false,
				ok: hasDnsRecord(zoneRecs, 'A', 'autoconfig', ipv4),
				help: `Serves http://autoconfig.${mailDomain.domain}/mail/config-v1.1.xml pointing to ${mxTarget} for zero-config login in Hyperbox & Thunderbird.`,
				inLocalDns: hasDnsRecord(zoneRecs, 'A', 'autoconfig', ipv4)
			},
			{
				label: 'SRV (CalDAV Calendar · RFC 6764)',
				dnsType: 'SRV',
				host: '_caldavs._tcp',
				value: `0 1 443 ${mxTarget}.`,
				dnsValue: `0 1 443 ${mxTarget}.`,
				priority: 0,
				required: false,
				ok: hasDnsRecord(zoneRecs, 'SRV', '_caldavs._tcp', mxTarget),
				help: `Auto-discovers CalDAV Calendar over HTTPS (https://${mxTarget}/dav/) in Hyperbox, Apple Calendar, Thunderbird & DAVx5.`,
				inLocalDns: hasDnsRecord(zoneRecs, 'SRV', '_caldavs._tcp', mxTarget)
			},
			{
				label: 'TXT (CalDAV Path · RFC 6764)',
				dnsType: 'TXT',
				host: '_caldavs._tcp',
				value: 'path=/dav/',
				dnsValue: 'path=/dav/',
				required: false,
				ok: hasDnsRecord(zoneRecs, 'TXT', '_caldavs._tcp', 'path=/dav/'),
				help: 'Specifies the Radicale CalDAV context path (/dav/) for RFC 6764 auto-discovery.',
				inLocalDns: hasDnsRecord(zoneRecs, 'TXT', '_caldavs._tcp', 'path=/dav/')
			},
			{
				label: 'SRV (CardDAV Contacts · RFC 6764)',
				dnsType: 'SRV',
				host: '_carddavs._tcp',
				value: `0 1 443 ${mxTarget}.`,
				dnsValue: `0 1 443 ${mxTarget}.`,
				priority: 0,
				required: false,
				ok: hasDnsRecord(zoneRecs, 'SRV', '_carddavs._tcp', mxTarget),
				help: `Auto-discovers CardDAV Contacts over HTTPS (https://${mxTarget}/dav/) in Apple Contacts, Thunderbird & DAVx5.`,
				inLocalDns: hasDnsRecord(zoneRecs, 'SRV', '_carddavs._tcp', mxTarget)
			},
			{
				label: 'TXT (CardDAV Path · RFC 6764)',
				dnsType: 'TXT',
				host: '_carddavs._tcp',
				value: 'path=/dav/',
				dnsValue: 'path=/dav/',
				required: false,
				ok: hasDnsRecord(zoneRecs, 'TXT', '_carddavs._tcp', 'path=/dav/'),
				help: 'Specifies the Radicale CardDAV context path (/dav/) for RFC 6764 auto-discovery.',
				inLocalDns: hasDnsRecord(zoneRecs, 'TXT', '_carddavs._tcp', 'path=/dav/')
			}
		);

		return records;
	});

	const requiredDnsRecords = $derived(mailDnsRecords.filter((r) => r.required));
	const optionalDnsRecords = $derived(mailDnsRecords.filter((r) => !r.required));

	const missingLocalDnsCount = $derived(
		mailDnsRecords.filter((r) => !r.inLocalDns).length
	);

	function buildBindZoneExport(): string {
		if (!mailDomain) return '';
		const lines: string[] = [
			`; Mail DNS & DKIM Records for ${mailDomain.domain}`,
			`; Generated by vPanel — Compatible with Cloudflare (Import BIND), Route53, DigitalOcean & BIND9`,
			`$ORIGIN ${mailDomain.domain}.`,
			`$TTL 300`,
			''
		];
		for (const rec of mailDnsRecords) {
			const nameCol = rec.host === '@' ? '@' : rec.host;
			if (rec.dnsType === 'MX') {
				lines.push(`${nameCol}\t300\tIN\tMX\t${rec.priority ?? 10}\t${rec.dnsValue}.`);
			} else if (rec.dnsType === 'A') {
				lines.push(`${nameCol}\t300\tIN\tA\t${rec.dnsValue}`);
			} else if (rec.dnsType === 'SRV') {
				lines.push(`${nameCol}\t300\tIN\tSRV\t${rec.dnsValue}`);
			} else {
				lines.push(`${nameCol}\t300\tIN\tTXT\t${quoteBindTxt(rec.dnsValue)}`);
			}
		}
		return `${lines.join('\n')}\n`;
	}

	function downloadBindZoneExport() {
		if (!mailDomain) return;
		const content = buildBindZoneExport();
		const blob = new Blob([content], { type: 'text/plain;charset=utf-8' });
		const url = URL.createObjectURL(blob);
		const a = document.createElement('a');
		a.href = url;
		a.download = `${mailDomain.domain}-mail-dns-cloudflare.txt`;
		document.body.appendChild(a);
		a.click();
		a.remove();
		URL.revokeObjectURL(url);
		toastStore.push('Exported Cloudflare / BIND zone file', {
			description: `${mailDomain.domain}-mail-dns-cloudflare.txt`,
			tone: 'ok'
		});
	}

	async function syncMailRecordsToDns() {
		if (!mailDomain || !matchedDnsZone || syncingToDns) return;
		const missing = mailDnsRecords.filter((r) => !r.inLocalDns);
		if (missing.length === 0) {
			toastStore.push('All mail DNS records already exist in vPanel DNS', { tone: 'ok' });
			panelStore.verifyMailDomainDns(mailDomain.id);
			return;
		}
		syncingToDns = true;
		let added = 0;
		let failed = 0;
		try {
			for (const rec of missing) {
				const payload: Omit<DnsRecord, 'id'> = {
					type: rec.dnsType,
					name: rec.host,
					content: rec.dnsValue,
					ttl: 300,
					priority: rec.priority
				};
				if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null) {
					const res = await addLiveDnsRecord(
						panelStore.liveApiBase,
						matchedDnsZone.id,
						payload,
						panelStore.liveNodeId()
					);
					if (res.ok) added += 1;
					else failed += 1;
				} else {
					panelStore.addDnsRecord(matchedDnsZone.id, payload);
					added += 1;
				}
			}
			if (panelStore.backendMode === 'live') {
				await panelStore.ensurePluginData('powerdns', { force: true });
			}
			panelStore.verifyMailDomainDns(mailDomain.id);
			toastStore.push(
				failed === 0
					? `Synced ${added} mail DNS record(s) to ${matchedDnsZone.domain}`
					: `Synced ${added} record(s), ${failed} failed`,
				{ tone: failed === 0 ? 'ok' : 'warn' }
			);
		} finally {
			syncingToDns = false;
		}
	}

	function openAddMailbox() {
		mbLocalPart = '';
		mbPassword = '';
		mbQuotaGb = mailDomain?.defaultQuotaGb ?? 5;
		addMailboxOpen = true;
	}

	function generateStrongPassword() {
		const chars = 'ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz23456789!@#$%&*';
		let out = '';
		for (let i = 0; i < 16; i++) {
			out += chars[Math.floor(Math.random() * chars.length)];
		}
		mbPassword = out;
	}

	async function handleAddMailbox(e: SubmitEvent) {
		e.preventDefault();
		if (!mailDomain || !mbLocalPart.trim()) return;
		const res = await panelStore.addMailMailbox({
			localPart: mbLocalPart,
			domain: mailDomain.domain,
			quotaGb: mbQuotaGb,
			password: mbPassword
		});
		addMailboxOpen = false;
		if (res && res.ok && (res.recoveryKey || res.generatedPassword)) {
			createdMailboxCreds = {
				address: res.address,
				generatedPassword: res.generatedPassword,
				recoveryKey: res.recoveryKey
			};
		}
	}

	function handleAddAlias(e: SubmitEvent) {
		e.preventDefault();
		if (!mailDomain || !alLocalPart.trim() || !alDestination.trim()) return;
		panelStore.addMailAlias({
			localPart: alLocalPart,
			domain: mailDomain.domain,
			destination: alDestination
		});
		alLocalPart = '';
		alDestination = '';
		addAliasOpen = false;
	}

	function handleSavePolicy(e: SubmitEvent) {
		e.preventDefault();
		if (!mailDomain) return;
		panelStore.updateMailDomainPolicy(mailDomain.id, {
			defaultQuotaGb: Number(policyQuotaGb) || 5,
			maxMailboxes: Number(policyMaxMailboxes) || 25,
			rateLimitPerHour: Number(policyRateLimit) || 100,
			catchAll: policyCatchAll
		});
	}

	async function handleDeleteDomain() {
		if (!mailDomain) return;
		const ok = await confirmStore.ask({
			title: 'Delete Mail Domain Permanently?',
			description:
				'Removes this mail domain along with all associated mailboxes, forwarding aliases, and DKIM keys.',
			target: `${mailDomain.domain} (${mailboxes.length} mailboxes · ${aliases.length} aliases)`,
			consequence:
				'Incoming emails for this domain will bounce and stored mailbox data will be removed.',
			confirmLabel: 'Hold to Delete Domain',
			mode: 'hold'
		});
		if (!ok) return;
		panelStore.removeMailDomain(mailDomain.id);
		await goto('/plugins/mail-suite');
	}

	async function copyText(val: string, label: string) {
		try {
			await navigator.clipboard.writeText(val);
			toastStore.push(`${label} copied`, { tone: 'ok' });
		} catch {
			toastStore.push('Could not copy automatically', { tone: 'warn' });
		}
	}
</script>

{#if !mailDomain}
	<div class="vp-card flex flex-col items-center justify-center p-10 text-center">
		<h3 class="text-sm font-semibold">Mail domain not found</h3>
		<p class="mt-1 text-xs" style="color: var(--text-secondary);">
			Domain <code class="font-mono">{domainParam}</code> is not configured on this server.
		</p>
		<a href="/plugins/mail-suite" class="vp-btn vp-btn-primary mt-4">
			<ArrowLeft size={14} />
			Back to Mail Domains
		</a>
	</div>
{:else}
	<div class="space-y-5">
		<!-- Breadcrumb + Domain Banner -->
		<div class="flex flex-col justify-between gap-3 sm:flex-row sm:items-center">
			<div class="space-y-1">
				<div class="flex items-center gap-2 text-xs" style="color: var(--text-muted);">
					<a href="/plugins/mail-suite" class="inline-flex items-center gap-1 hover:underline">
						<ArrowLeft size={13} />
						Domains
					</a>
					<span>/</span>
					<span class="font-mono" style="color: var(--text-primary);">{mailDomain.domain}</span>
				</div>
				<div class="flex flex-wrap items-center gap-2">
					<h3 class="font-mono text-base font-semibold">{mailDomain.domain}</h3>
					{#if mailDomain.status === 'active'}
						<Badge tone="ok" dot>Active</Badge>
					{:else}
						<Badge tone="warn" dot>Pending DNS</Badge>
					{/if}
					<Badge tone={dnsPassedCount === 4 ? 'ok' : 'warn'}>
						DNS {dnsPassedCount}/4 Verified
					</Badge>
				</div>
			</div>

			<div class="flex flex-wrap items-center gap-2">
				{#if activeTab === 'mailboxes'}
					<button type="button" class="vp-btn vp-btn-primary" onclick={openAddMailbox}>
						<Plus size={14} />
						Add Mailbox
					</button>
				{:else if activeTab === 'aliases'}
					<button type="button" class="vp-btn vp-btn-primary" onclick={() => (addAliasOpen = true)}>
						<Plus size={14} />
						Add Alias
					</button>
				{:else if activeTab === 'dns'}
					<button
						type="button"
						class="vp-btn vp-btn-primary"
						onclick={() => panelStore.verifyMailDomainDns(mailDomain.id)}
					>
						<CheckCircle2 size={14} />
						Verify DNS Records
					</button>
				{/if}
			</div>
		</div>

		<!-- Beginner-Friendly DNS Callout when incomplete -->
		{#if dnsPassedCount < 4 && activeTab !== 'dns'}
			<div
				class="flex flex-col justify-between gap-3 rounded-xl border px-4 py-3 text-xs sm:flex-row sm:items-center"
				style="background: var(--warn-soft); border-color: color-mix(in srgb, var(--warn) 30%, transparent);"
			>
				<div>
					<p class="font-semibold" style="color: var(--warn);">
						Complete DNS setup ({dnsPassedCount}/4 records verified)
					</p>
					<p class="mt-0.5" style="color: var(--text-secondary);">
						Copy your MX, SPF, DKIM, and DMARC records so emails don’t land in spam folders.
					</p>
				</div>
				<button
					type="button"
					class="vp-btn vp-btn-secondary shrink-0 self-start sm:self-auto"
					onclick={() => (activeTab = 'dns')}
				>
					Open DNS Guide →
				</button>
			</div>
		{/if}

		<!-- Per-Domain Focused Tabs -->
		<div
			class="inline-flex flex-wrap rounded-lg border p-0.5 text-xs"
			style="background: var(--bg-surface-subtle); border-color: var(--border-subtle);"
			role="tablist"
			aria-label="Domain sections"
		>
			{#each [
				{ id: 'mailboxes', label: `Mailboxes (${mailboxes.length})`, icon: Mail },
				{ id: 'aliases', label: `Aliases (${aliases.length})`, icon: Forward },
				{ id: 'dns', label: `DNS & DKIM (${dnsPassedCount}/4)`, icon: ShieldCheck },
				{ id: 'policy', label: 'Domain Policy', icon: SlidersHorizontal }
			] as tab (tab.id)}
				<button
					type="button"
					role="tab"
					aria-selected={activeTab === tab.id}
					onclick={() => (activeTab = tab.id as typeof activeTab)}
					class="inline-flex items-center gap-1.5 rounded-md px-3 py-1.5 font-medium transition-colors"
					style={activeTab === tab.id
						? 'background: var(--bg-surface); color: var(--text-primary); box-shadow: var(--shadow-sm);'
						: 'color: var(--text-secondary);'}
				>
					<tab.icon size={13} />
					<span>{tab.label}</span>
				</button>
			{/each}
		</div>

		<!-- TAB 1: MAILBOXES (SCOPED TO THIS DOMAIN) -->
		{#if activeTab === 'mailboxes'}
			<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
			<div tabindex="0" role="region" aria-label="Domain mailboxes" class="vp-table-wrapper">
				<table class="vp-table">
					<thead>
						<tr>
							<th>Mailbox</th>
							<th>Storage Usage</th>
							<th>Status</th>
							<th class="text-right">{t('common.actions')}</th>
						</tr>
					</thead>
					<tbody>
						{#if mailboxes.length === 0}
							<tr>
								<td colspan="4" class="py-10 text-center text-xs" style="color: var(--text-muted);">
									No mailboxes yet for <span class="font-mono">{mailDomain.domain}</span>. Click
									<strong>Add Mailbox</strong> above to create one.
								</td>
							</tr>
						{:else}
							{#each mailboxes as mb (mb.id)}
								<tr>
									<th scope="row" class="font-mono text-xs">{mb.address}</th>
									<td>
										<div class="w-40 space-y-1">
											<div class="flex justify-between font-mono text-[11px]" style="color: var(--text-secondary);">
												<span>
													{mb.usedMb >= 1024 ? `${(mb.usedMb / 1024).toFixed(2)} GB` : `${mb.usedMb} MB`}
												</span>
												<span>{mb.quotaGb} GB</span>
											</div>
											<div class="h-1.5 w-full overflow-hidden rounded-full" style="background: var(--bg-surface-subtle);">
												<div
													class="h-full rounded-full"
													style="width: {Math.min(100, Math.max(3, (mb.usedMb / (mb.quotaGb * 1024)) * 100))}%; background: var(--accent);"
												></div>
											</div>
										</div>
									</td>
									<td>
										{#if mb.status === 'active'}
											<Badge tone="ok" dot>Active</Badge>
										{:else}
											<Badge tone="warn" dot>Suspended</Badge>
										{/if}
									</td>
									<td>
										<div class="flex items-center justify-end gap-1">
											<a
												href="/webmail?email={encodeURIComponent(mb.address)}"
												class="vp-btn vp-btn-primary px-2 py-1 text-xs"
											>
												<ExternalLink size={12} />
												Webmail
											</a>
											<button
												type="button"
												class="vp-btn vp-btn-secondary px-2 py-1 text-xs"
												onclick={() => (clientSetupEmail = mb.address)}
											>
												Client Setup
											</button>
											<button
												type="button"
												class="vp-btn vp-btn-ghost p-1.5"
												aria-label="Out-of-Office & Sieve filters for {mb.address}"
												title="Out-of-Office & Sieve Filters"
												onclick={() => void openSieveModal({ id: mb.id, address: mb.address })}
											>
												<Filter size={14} />
											</button>
											<button
												type="button"
												class="vp-btn vp-btn-ghost p-1.5"
												aria-label="Change password for {mb.address}"
												title="Change Password"
												onclick={() => openChangePassword({ id: mb.id, address: mb.address })}
											>
												<KeyRound size={14} />
											</button>
											<button
												type="button"
												class="vp-btn vp-btn-ghost p-1.5"
												aria-label="Edit quota for {mb.address}"
												title="Edit Quota"
												onclick={() => {
													editQuotaTarget = { id: mb.id, address: mb.address, quotaGb: mb.quotaGb };
													editQuotaGb = mb.quotaGb;
												}}
											>
												<SlidersHorizontal size={14} />
											</button>
											<button
												type="button"
												class="vp-btn vp-btn-ghost p-1.5"
												aria-label="Toggle {mb.address}"
												onclick={() => panelStore.toggleMailMailboxStatus(mb.id)}
											>
												<Power size={14} />
											</button>
											<button
												type="button"
												class="vp-btn vp-btn-ghost p-1.5"
												style="color: var(--danger);"
												aria-label="Delete {mb.address}"
												onclick={async () => {
													const ok = await confirmStore.ask({
														title: 'Delete Mailbox Permanently?',
														description:
															'Removes this IMAP/SMTP account and permanently deletes all stored emails in this mailbox.',
														target: `${mb.address} (${mb.usedMb} MB used)`,
														consequence:
															'Deleted email messages cannot be recovered unless restored from a backup.',
														confirmLabel: 'Hold to Delete Mailbox',
														mode: 'hold'
													});
													if (ok) panelStore.removeMailMailbox(mb.id);
												}}
											>
												<Trash2 size={14} />
											</button>
										</div>
									</td>
								</tr>
							{/each}
						{/if}
					</tbody>
				</table>
			</div>

		<!-- TAB 2: ALIASES -->
		{:else if activeTab === 'aliases'}
			<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
			<div tabindex="0" role="region" aria-label="Domain aliases" class="vp-table-wrapper">
				<table class="vp-table">
					<thead>
						<tr>
							<th>Alias</th>
							<th>Forwards To</th>
							<th>Status</th>
							<th class="text-right">{t('common.actions')}</th>
						</tr>
					</thead>
					<tbody>
						{#if aliases.length === 0}
							<tr>
								<td colspan="4" class="py-10 text-center text-xs" style="color: var(--text-muted);">
									No forwarding aliases for <span class="font-mono">{mailDomain.domain}</span>.
								</td>
							</tr>
						{:else}
							{#each aliases as al (al.id)}
								<tr>
									<th scope="row" class="font-mono text-xs">{al.source}</th>
									<td class="font-mono text-xs" style="color: var(--text-secondary);">
										{al.destination}
									</td>
									<td>
										<Badge tone={al.enabled ? 'ok' : 'warn'} dot>
											{al.enabled ? 'Active' : 'Paused'}
										</Badge>
									</td>
									<td>
										<div class="flex justify-end gap-1">
											<button
												type="button"
												class="vp-btn vp-btn-ghost p-1.5"
												aria-label="Toggle alias {al.source}"
												title={al.enabled ? 'Pause Alias' : 'Enable Alias'}
												onclick={() => void handleToggleAlias(al.id, al.source)}
											>
												<Power size={14} />
											</button>
											<button
												type="button"
												class="vp-btn vp-btn-ghost p-1.5"
												style="color: var(--danger);"
												aria-label="Delete alias {al.source}"
												onclick={async () => {
													const ok = await confirmStore.ask({
														title: 'Delete Mail Forwarding Alias?',
														description: 'Stops forwarding incoming mail from this alias address.',
														target: `${al.source} → ${al.destination}`,
														confirmLabel: 'Delete Alias'
													});
													if (ok) panelStore.removeMailAlias(al.id);
												}}
											>
												<Trash2 size={14} />
											</button>
										</div>
									</td>
								</tr>
							{/each}
						{/if}
					</tbody>
				</table>
			</div>

		<!-- TAB 3: DNS & DKIM DELIVERABILITY -->
		{:else if activeTab === 'dns'}
			<div class="space-y-4">
				<!-- Auto-Connect DNS Plugin & External DNS Export Bar -->
				<div
					class="vp-card p-4 space-y-3"
					style={matchedDnsZone
						? 'border-color: color-mix(in srgb, var(--ok) 35%, var(--border-subtle));'
						: ''}
				>
					<div class="flex flex-col justify-between gap-3 lg:flex-row lg:items-center">
						<div class="space-y-1">
							<div class="flex flex-wrap items-center gap-2">
								<Globe size={15} style="color: var(--accent);" />
								<h4 class="text-sm font-semibold">DNS Integration &amp; External Export</h4>
								{#if dnsPluginActive && matchedDnsZone}
									<Badge tone="ok" dot>Connected to vPanel DNS ({matchedDnsZone.domain})</Badge>
								{:else if dnsPluginActive}
									<Badge tone="warn">vPanel DNS Active · Zone Not Found</Badge>
								{:else}
									<Badge tone="neutral">External DNS (Cloudflare / Route53 / Other)</Badge>
								{/if}
								{#if primaryMailHost}
									<Badge tone="info">
										{isPrimaryMailDomain ? 'Primary Mail Host' : 'Shared Mail Host'}: {primaryMailHost}
									</Badge>
								{/if}
							</div>
							<p class="text-xs" style="color: var(--text-secondary);">
								{#if dnsPluginActive && matchedDnsZone}
									{#if missingLocalDnsCount > 0}
										Found matching zone <code class="font-mono font-semibold">{matchedDnsZone.domain}</code> with {missingLocalDnsCount} missing mail record(s). Sync all records in 1 click.
									{:else}
										All mail DNS records (MX, SPF, DKIM, DMARC, MTA-STS, TLS-RPT, SRV &amp; Autoconfig) are already published in your vPanel DNS zone.
									{/if}
								{:else if dnsPluginActive}
									Create zone <code class="font-mono font-semibold">{mailDomain.domain}</code> in the DNS plugin to enable 1-click auto-sync, or export the BIND file below for Cloudflare.
								{:else}
									Use 1-click Copy or export the RFC 1035 BIND file (<code class="font-mono">.txt</code>) to import directly into Cloudflare DNS, Route53, DigitalOcean, or Hostinger.
								{/if}
							</p>
							{#if primaryMailHost && !isPrimaryMailDomain}
								<p class="text-xs" style="color: var(--text-muted);">
									Multi-domain mode: MX &amp; SRV auto-discovery point to primary TLS-verified host <code class="font-mono font-semibold">{primaryMailHost}</code> so Hyperbox, Thunderbird &amp; Apple Mail connect with zero certificate warnings.
								</p>
							{/if}
						</div>

						<div class="flex flex-wrap items-center gap-2 shrink-0">
							{#if dnsPluginActive && matchedDnsZone}
								<button
									type="button"
									class="vp-btn vp-btn-primary text-xs"
									disabled={syncingToDns}
									onclick={() => void syncMailRecordsToDns()}
								>
									<Zap size={13} />
									{syncingToDns
										? 'Syncing...'
										: missingLocalDnsCount > 0
											? `Auto-Sync ${missingLocalDnsCount} to vPanel DNS`
											: 'Re-Verify in vPanel DNS'}
								</button>
							{:else if dnsPluginActive}
								<a href="/plugins/powerdns" class="vp-btn vp-btn-primary text-xs">
									<Plus size={13} />
									Create Zone in DNS Plugin
								</a>
							{/if}
							<button
								type="button"
								class="vp-btn vp-btn-secondary text-xs"
								onclick={() => void copyText(buildBindZoneExport(), 'All Mail DNS (BIND format)')}
							>
								<Copy size={13} />
								Copy All (BIND)
							</button>
							<button
								type="button"
								class="vp-btn vp-btn-secondary text-xs"
								onclick={downloadBindZoneExport}
							>
								<Download size={13} />
								Export Cloudflare / BIND (.txt)
							</button>
						</div>
					</div>
				</div>

				<!-- CalDAV & CardDAV (Calendar & Contacts Sync) Status & Setup Card -->
				<div
					class="vp-card p-4 space-y-3"
					style={mailHealth?.caldavActive
						? 'border-color: color-mix(in srgb, var(--ok) 35%, var(--border-subtle));'
						: ''}
				>
					<div class="flex flex-col justify-between gap-3 lg:flex-row lg:items-center">
						<div class="space-y-1">
							<div class="flex flex-wrap items-center gap-2">
								<Calendar size={15} style="color: var(--accent);" />
								<h4 class="text-sm font-semibold">CalDAV &amp; CardDAV (Calendar &amp; Contacts Sync)</h4>
								{#if mailHealth?.caldavActive}
									<Badge tone="ok" dot>Active · Radicale :5232</Badge>
								{:else if panelStore.backendMode === 'live'}
									<Badge tone="neutral">Optional · Not Installed</Badge>
								{:else}
									<Badge tone="ok" dot>Ready (Radicale)</Badge>
								{/if}
							</div>
							<p class="text-xs" style="color: var(--text-secondary);">
								Sync calendars &amp; address books across Hyperbox, Apple Calendar/Contacts, Thunderbird, and DAVx5 using the same mailbox email &amp; password at
								<code class="font-mono font-semibold">https://{primaryMailHost}/dav/</code>.
							</p>
						</div>

						<div class="flex flex-wrap items-center gap-2 shrink-0">
							<button
								type="button"
								class="vp-btn vp-btn-secondary text-xs"
								onclick={() => void copyText(`https://${primaryMailHost}/dav/`, 'CalDAV / CardDAV URL')}
							>
								<Copy size={13} />
								Copy DAV URL
							</button>
							{#if panelStore.backendMode === 'live' && !mailHealth?.caldavActive}
								<button
									type="button"
									class="vp-btn vp-btn-primary text-xs"
									onclick={() =>
										void copyText(
											`curl -fsSL https://raw.githubusercontent.com/supardi-net/vpanel/main/scripts/setup-stack.sh | sudo sh -s -- --caldav --mail-domain ${primaryMailHost.replace(/^mail\./, '')}`,
											'1-Line CalDAV Setup Command'
										)}
								>
									<Copy size={13} />
									Copy 1-Line CalDAV Setup
								</button>
								<button
									type="button"
									class="vp-btn vp-btn-secondary text-xs"
									disabled={checkingCaldav}
									onclick={() => void refreshCaldavHealth()}
								>
									<RefreshCw size={13} class={checkingCaldav ? 'animate-spin' : ''} />
									Re-Check
								</button>
							{/if}
						</div>
					</div>
				</div>

				<div class="vp-card p-4">
					<div class="flex flex-col justify-between gap-3 sm:flex-row sm:items-center">
						<div>
							<h4 class="text-sm font-semibold">DKIM Key Management</h4>
							<p class="mt-0.5 text-xs" style="color: var(--text-secondary);">
								Selector <code class="font-mono font-semibold">{mailDomain.dkimSelector}</code> ·
								RSA <code class="font-mono font-semibold">{mailDomain.dkimBits}-bit</code>. Rotate
								periodically for enterprise compliance.
							</p>
						</div>
						<div class="flex items-center gap-2">
							<button
								type="button"
								class="vp-btn vp-btn-secondary"
								onclick={() => panelStore.rotateMailDomainDkim(mailDomain.id, 2048)}
							>
								<RefreshCw size={13} />
								Rotate 2048-bit
							</button>
							<button
								type="button"
								class="vp-btn vp-btn-secondary"
								onclick={() => panelStore.rotateMailDomainDkim(mailDomain.id, 4096)}
							>
								<KeyRound size={13} />
								Rotate 4096-bit
							</button>
						</div>
					</div>
				</div>

				{#snippet dnsRecordCard(rec: MailDnsSpec)}
					<div class="vp-card space-y-2 p-4">
						<div class="flex flex-wrap items-center justify-between gap-2">
							<div class="flex flex-wrap items-center gap-2">
								<span class="font-mono font-semibold">{rec.label}</span>
								<span class="font-mono" style="color: var(--text-muted);">
									Host: {rec.host}
								</span>
							</div>
							<div class="flex flex-wrap items-center gap-1.5">
								{#if rec.required}
									<Badge tone={rec.ok ? 'ok' : 'warn'}>{rec.ok ? 'Verified' : 'Pending'}</Badge>
								{:else}
									<Badge tone={rec.ok ? 'ok' : 'neutral'}>{rec.ok ? 'Published' : 'Optional'}</Badge>
								{/if}
								<button
									type="button"
									class="vp-btn vp-btn-ghost px-2 py-1 text-xs"
									onclick={() => void copyText(rec.host, `${rec.label} Host`)}
								>
									<Copy size={12} />
									Host
								</button>
								<button
									type="button"
									class="vp-btn vp-btn-ghost px-2 py-1 text-xs"
									onclick={() => void copyText(rec.value, `${rec.label} Value`)}
								>
									<Copy size={12} />
									Value
								</button>
							</div>
						</div>
						<code
							class="block overflow-x-auto rounded-lg px-3 py-2 font-mono text-[11px]"
							style="background: var(--bg-surface-subtle); color: var(--text-primary);"
						>
							{rec.value}
						</code>
						<p class="text-[11px]" style="color: var(--text-muted);">{rec.help}</p>
					</div>
				{/snippet}

				<!-- Section 1: Required for 10/10 Mail Deliverability -->
				<div class="space-y-2.5 text-xs">
					<div class="flex flex-wrap items-center justify-between gap-2 pt-1">
						<div class="flex flex-wrap items-center gap-2">
							<ShieldCheck size={15} style="color: var(--ok);" />
							<h4 class="text-sm font-semibold">Required for 10/10 Mail Deliverability</h4>
							<Badge tone={dnsPassedCount === 4 ? 'ok' : 'warn'} dot>
								{requiredDnsRecords.filter((r) => r.ok).length}/{requiredDnsRecords.length} Verified
							</Badge>
						</div>
						<span class="text-xs" style="color: var(--text-muted);">
							Essential records for 10/10 mail-tester score &amp; Gmail/Outlook inbox placement.
						</span>
					</div>
					{#each requiredDnsRecords as rec (rec.label)}
						{@render dnsRecordCard(rec)}
					{/each}
				</div>

				<!-- Section 2: Optional Auto-Discovery, Enterprise TLS & CalDAV/CardDAV -->
				<div class="space-y-2.5 text-xs">
					<div class="flex flex-wrap items-center justify-between gap-2 pt-2">
						<div class="flex flex-wrap items-center gap-2">
							<Globe size={15} style="color: var(--text-secondary);" />
							<h4 class="text-sm font-semibold">Optional — Auto-Discovery, Enterprise TLS &amp; Calendar/Contacts</h4>
							<Badge tone="neutral">
								{optionalDnsRecords.filter((r) => r.ok).length}/{optionalDnsRecords.length} Published
							</Badge>
						</div>
						<span class="text-xs" style="color: var(--text-muted);">
							Not required for 10/10 score. Enables Hyperbox/Apple Mail auto-setup, MTA-STS &amp; CalDAV/CardDAV.
						</span>
					</div>
					{#each optionalDnsRecords as rec (rec.label)}
						{@render dnsRecordCard(rec)}
					{/each}
				</div>
			</div>

		<!-- TAB 4: DOMAIN POLICY & LIMITS -->
		{:else}
			<div class="space-y-5">
				<form onsubmit={handleSavePolicy} class="vp-card space-y-4 p-5">
					<div>
						<h4 class="text-sm font-semibold">Domain Quota & Rate Limits</h4>
						<p class="mt-0.5 text-xs" style="color: var(--text-secondary);">
							Protect IP reputation by capping outbound volume per domain.
						</p>
					</div>

					<div class="grid grid-cols-1 gap-4 sm:grid-cols-3">
						<label class="block space-y-1.5 text-xs font-medium">
							<span>Default Quota (GB)</span>
							<input
								type="number"
								min="1"
								max="500"
								bind:value={policyQuotaGb}
								class="vp-input w-full font-mono"
							/>
						</label>
						<label class="block space-y-1.5 text-xs font-medium">
							<span>Max Mailboxes</span>
							<input
								type="number"
								min="1"
								max="1000"
								bind:value={policyMaxMailboxes}
								class="vp-input w-full font-mono"
							/>
						</label>
						<label class="block space-y-1.5 text-xs font-medium">
							<span>Outbound Limit / Hour</span>
							<input
								type="number"
								min="10"
								max="10000"
								bind:value={policyRateLimit}
								class="vp-input w-full font-mono"
							/>
						</label>
					</div>

					<label class="flex items-start gap-2.5 pt-1 text-xs">
						<input
							type="checkbox"
							bind:checked={policyCatchAll}
							class="mt-0.5 size-4 accent-indigo-500"
						/>
						<span>
							<strong class="block font-medium">Enable Catch-All Routing</strong>
							<span style="color: var(--text-secondary);">
								Accept mail sent to unknown usernames on {mailDomain.domain}.
							</span>
						</span>
					</label>

					<div class="flex justify-end pt-2">
						<button type="submit" class="vp-btn vp-btn-primary">
							<Save size={14} />
							Save Domain Policy
						</button>
					</div>
				</form>

				<section class="vp-card flex flex-col justify-between gap-4 p-5 sm:flex-row sm:items-center">
					<div>
						<h4 class="text-sm font-semibold">Remove Mail Domain</h4>
						<p class="mt-0.5 text-xs" style="color: var(--text-secondary);">
							Deletes <code class="font-mono">{mailDomain.domain}</code> along with its {mailboxes.length}
							mailboxes and {aliases.length} aliases.
						</p>
					</div>
					<button
						type="button"
						class="vp-btn vp-btn-danger shrink-0 self-start sm:self-auto"
						onclick={() => void handleDeleteDomain()}
					>
						<Trash2 size={14} />
						Delete Domain
					</button>
				</section>
			</div>
		{/if}
	</div>

	<!-- MODAL: Add Mailbox (locked to this domain!) -->
	<Modal
		open={addMailboxOpen}
		title="Add Mailbox — {mailDomain.domain}"
		subtitle="Automatically scoped to @{mailDomain.domain}."
		onclose={() => (addMailboxOpen = false)}
	>
		<form id="domain-add-mailbox-form" onsubmit={handleAddMailbox} class="space-y-4">
			<div class="space-y-1.5">
				<span class="block text-xs font-medium">Email Address</span>
				<div class="flex items-center">
					<!-- svelte-ignore a11y_autofocus -->
					<input
						type="text"
						required
						autofocus
						bind:value={mbLocalPart}
						placeholder="sales"
						aria-label="Mailbox username"
						class="vp-input min-w-0 flex-1 rounded-r-none font-mono"
					/>
					<span
						class="rounded-r-lg border border-l-0 px-3 py-2 font-mono text-xs"
						style="background: var(--bg-surface-subtle); border-color: var(--border-subtle); color: var(--text-secondary);"
					>
						@{mailDomain.domain}
					</span>
				</div>
			</div>

			<div class="space-y-1.5">
				<div class="flex items-center justify-between text-xs">
					<span class="font-medium">Password</span>
					<button
						type="button"
						class="font-medium hover:underline"
						style="color: var(--accent);"
						onclick={generateStrongPassword}
					>
						Generate strong password
					</button>
				</div>
				<div class="relative">
					<input
						type={showMbPassword ? 'text' : 'password'}
						required
						autocomplete="new-password"
						bind:value={mbPassword}
						placeholder="Click Generate or enter strong password"
						aria-label="Initial Password"
						class="vp-input w-full pr-10 font-mono"
					/>
					<button
						type="button"
						class="absolute inset-y-0 right-0 flex items-center px-3"
						style="color: var(--text-muted);"
						aria-label={showMbPassword ? 'Hide password' : 'Show password'}
						onclick={() => (showMbPassword = !showMbPassword)}
					>
						{#if showMbPassword}
							<EyeOff size={15} />
						{:else}
							<Eye size={15} />
						{/if}
					</button>
				</div>
			</div>

			<label class="block max-w-[12rem] space-y-1.5 text-xs font-medium">
				<span>Storage Quota (GB)</span>
				<input
					type="number"
					min="1"
					max="500"
					bind:value={mbQuotaGb}
					class="vp-input w-full font-mono"
				/>
			</label>
		</form>

		{#snippet footer()}
			<button
				type="button"
				class="vp-btn vp-btn-secondary"
				onclick={() => (addMailboxOpen = false)}
			>
				{t('common.cancel')}
			</button>
			<button type="submit" form="domain-add-mailbox-form" class="vp-btn vp-btn-primary">
				<Plus size={14} />
				Create Mailbox
			</button>
		{/snippet}
	</Modal>

	<!-- MODAL: Add Alias -->
	<Modal
		open={addAliasOpen}
		title="Add Alias — {mailDomain.domain}"
		subtitle="Forward incoming mail to any internal or external address."
		onclose={() => (addAliasOpen = false)}
	>
		<form id="domain-add-alias-form" onsubmit={handleAddAlias} class="space-y-4">
			<div class="space-y-1.5">
				<span class="block text-xs font-medium">Source Alias</span>
				<div class="flex items-center">
					<!-- svelte-ignore a11y_autofocus -->
					<input
						type="text"
						required
						autofocus
						bind:value={alLocalPart}
						placeholder="support"
						aria-label="Alias username"
						class="vp-input min-w-0 flex-1 rounded-r-none font-mono"
					/>
					<span
						class="rounded-r-lg border border-l-0 px-3 py-2 font-mono text-xs"
						style="background: var(--bg-surface-subtle); border-color: var(--border-subtle); color: var(--text-secondary);"
					>
						@{mailDomain.domain}
					</span>
				</div>
			</div>

			<label class="block space-y-1.5 text-xs font-medium">
				<span>Forward Destination</span>
				<input
					type="email"
					required
					bind:value={alDestination}
					placeholder="admin@{mailDomain.domain}"
					class="vp-input w-full font-mono"
				/>
			</label>
		</form>

		{#snippet footer()}
			<button type="button" class="vp-btn vp-btn-secondary" onclick={() => (addAliasOpen = false)}>
				{t('common.cancel')}
			</button>
			<button type="submit" form="domain-add-alias-form" class="vp-btn vp-btn-primary">
				<Plus size={14} />
				Save Alias
			</button>
		{/snippet}
	</Modal>

	<!-- MODAL: Beginner-Friendly Mail Client Setup (IMAP/SMTP) -->
	<Modal
		open={clientSetupEmail !== null}
		title="Mail Client Setup (IMAP / SMTP)"
		subtitle="Use these settings in Apple Mail, Outlook, Thunderbird, or Gmail."
		onclose={() => (clientSetupEmail = null)}
	>
		{#if clientSetupEmail}
			<div class="space-y-3 text-xs">
				<div class="vp-card-subtle divide-y" style="border-color: var(--border-subtle);">
					<div class="flex justify-between p-3">
						<span style="color: var(--text-secondary);">Username</span>
						<span class="font-mono font-semibold">{clientSetupEmail}</span>
					</div>
					<div class="flex justify-between p-3">
						<span style="color: var(--text-secondary);">Incoming IMAP Server</span>
						<span class="font-mono font-semibold">mail.{mailDomain.domain} : 993 (SSL/TLS)</span>
					</div>
					<div class="flex justify-between p-3">
						<span style="color: var(--text-secondary);">Outgoing SMTP Server</span>
						<span class="font-mono font-semibold">mail.{mailDomain.domain} : 587 (STARTTLS)</span>
					</div>
					<div class="flex justify-between p-3">
						<span style="color: var(--text-secondary);">Alternative SMTPS</span>
						<span class="font-mono font-semibold">mail.{mailDomain.domain} : 465 (SSL/TLS)</span>
					</div>
				</div>
			</div>
		{/if}

		{#snippet footer()}
			<button
				type="button"
				class="vp-btn vp-btn-primary"
				onclick={() => (clientSetupEmail = null)}
			>
				Done
			</button>
		{/snippet}
	</Modal>

	<!-- Change Mailbox Password Modal -->
	<Modal
		open={changePassTarget !== null}
		title={changePassTarget ? `Change Password — ${changePassTarget.address}` : 'Change Password'}
		subtitle="Re-hashes credentials with Argon2id in Dovecot virtual users & reloads immediately."
		onclose={() => {
			changePassTarget = null;
			generatedNewPassword = null;
		}}
	>
		{#if generatedNewPassword}
			<div class="space-y-3 text-xs">
				<div
					class="rounded-xl border p-3.5 space-y-2"
					style="background: var(--ok-soft); border-color: color-mix(in srgb, var(--ok) 30%, transparent);"
				>
					<p class="font-semibold" style="color: var(--ok);">
						New One-Time Password Generated
					</p>
					<p style="color: var(--text-secondary);">
						Copy this password now — only the Argon2id hash is stored on disk.
					</p>
					<div class="flex items-center justify-between gap-2 rounded-lg border px-3 py-2 font-mono text-xs" style="background: var(--bg-surface); border-color: var(--border-subtle);">
						<span class="select-all break-all font-semibold">{generatedNewPassword}</span>
						<button
							type="button"
							class="vp-btn vp-btn-secondary px-2 py-1 text-xs shrink-0"
							onclick={() => generatedNewPassword && void copyText(generatedNewPassword, 'Mailbox password')}
						>
							<Copy size={12} />
							Copy
						</button>
					</div>
				</div>
			</div>
		{:else}
			<form id="change-mailbox-pass-form" onsubmit={handleChangePassword} class="space-y-3.5 text-xs">
				<div
					class="rounded-xl border p-3 leading-relaxed"
					style="background: var(--warn-soft); border-color: color-mix(in srgb, var(--warn) 35%, transparent); color: var(--text-secondary);"
				>
					<strong style="color: var(--warn);">Zero-Access Encryption Warning:</strong>
					Because emails are encrypted at rest with the user’s personal EC P-256 key (<code class="font-mono">mail_crypt</code>),
					an Admin force-reset cannot re-wrap existing keys. Ask the user to rotate their password inside
					<code class="font-mono">/webmail</code> or unlock with their <code class="font-mono">VPMAIL-...</code>
					Recovery Key to keep existing encrypted mail readable.
				</div>
				<div class="space-y-1.5">
					<div class="flex items-center justify-between">
						<label for="mb-new-pass" class="font-medium">New Password (leave blank to auto-generate)</label>
						<button
							type="button"
							class="font-medium hover:underline"
							style="color: var(--accent);"
							onclick={generateModalPass}
						>
							Generate strong
						</button>
					</div>
					<div class="relative">
						<!-- svelte-ignore a11y_autofocus -->
						<input
							id="mb-new-pass"
							type={showNewMailboxPassword ? 'text' : 'password'}
							autofocus
							autocomplete="new-password"
							bind:value={newMailboxPassword}
							placeholder="At least 8 characters (or leave blank)"
							class="vp-input w-full pr-10 font-mono"
						/>
						<button
							type="button"
							class="absolute inset-y-0 right-0 flex items-center px-3"
							style="color: var(--text-muted);"
							aria-label={showNewMailboxPassword ? 'Hide password' : 'Show password'}
							onclick={() => (showNewMailboxPassword = !showNewMailboxPassword)}
						>
							{#if showNewMailboxPassword}
								<EyeOff size={15} />
							{:else}
								<Eye size={15} />
							{/if}
						</button>
					</div>
				</div>
			</form>
		{/if}
		{#snippet footer()}
			{#if generatedNewPassword}
				<button
					type="button"
					class="vp-btn vp-btn-primary"
					onclick={() => {
						changePassTarget = null;
						generatedNewPassword = null;
					}}
				>
					Done
				</button>
			{:else}
				<button type="button" class="vp-btn vp-btn-secondary" onclick={() => (changePassTarget = null)}>
					{t('common.cancel')}
				</button>
				<button
					type="submit"
					form="change-mailbox-pass-form"
					class="vp-btn vp-btn-primary"
					disabled={changingPass}
				>
					<KeyRound size={13} />
					{changingPass ? 'Updating…' : 'Update Password'}
				</button>
			{/if}
		{/snippet}
	</Modal>

	<!-- Edit Mailbox Quota Modal -->
	<Modal
		open={editQuotaTarget !== null}
		title={editQuotaTarget ? `Edit Quota — ${editQuotaTarget.address}` : 'Edit Quota'}
		subtitle="Adjusts Dovecot storage quota without interrupting mail delivery."
		onclose={() => (editQuotaTarget = null)}
	>
		<form id="edit-mailbox-quota-form" onsubmit={handleSaveQuota} class="space-y-3.5 text-xs">
			<label class="block space-y-1.5 font-medium">
				<span>Storage Quota (GB)</span>
				<!-- svelte-ignore a11y_autofocus -->
				<input
					type="number"
					min="1"
					max="500"
					required
					autofocus
					bind:value={editQuotaGb}
					class="vp-input w-full font-mono"
				/>
			</label>
		</form>
		{#snippet footer()}
			<button type="button" class="vp-btn vp-btn-secondary" onclick={() => (editQuotaTarget = null)}>
				{t('common.cancel')}
			</button>
			<button
				type="submit"
				form="edit-mailbox-quota-form"
				class="vp-btn vp-btn-primary"
				disabled={savingQuota}
			>
				<Save size={13} />
				{savingQuota ? 'Saving…' : 'Save Quota'}
			</button>
		{/snippet}
	</Modal>

	<!-- Out-of-Office Auto-Responder & Sieve Filter Rules Modal -->
	<Modal
		open={sieveTarget !== null}
		title={sieveTarget ? `Auto-Responder & Sieve Rules — ${sieveTarget.address}` : 'Auto-Responder & Sieve'}
		subtitle="Writes genuine RFC 5228 / RFC 5230 Dovecot Sieve rules (.dovecot.sieve)."
		size="lg"
		onclose={() => (sieveTarget = null)}
	>
		{#if loadingSieve}
			<div class="space-y-2.5" aria-busy="true">
				<div class="vp-skeleton h-8 w-full rounded"></div>
				<div class="vp-skeleton h-20 w-full rounded"></div>
			</div>
		{:else}
			<div class="space-y-5 text-xs">
				<!-- Out-of-Office Section -->
				<form onsubmit={handleSaveAutoResponder} class="vp-card-subtle space-y-3 p-3.5">
					<div class="flex items-center justify-between">
						<span class="font-semibold">Out-of-Office Auto-Responder (RFC 5230 Vacation)</span>
						<label class="inline-flex items-center gap-2 font-medium">
							<input type="checkbox" bind:checked={oooEnabled} class="size-4 accent-indigo-500" />
							<span>{oooEnabled ? 'Enabled' : 'Disabled'}</span>
						</label>
					</div>
					<div class="grid grid-cols-1 gap-2.5 sm:grid-cols-2">
						<label class="block space-y-1">
							<span>Start Date (optional)</span>
							<input type="date" bind:value={oooStart} class="vp-input w-full font-mono text-xs" />
						</label>
						<label class="block space-y-1">
							<span>End Date (optional)</span>
							<input type="date" bind:value={oooEnd} class="vp-input w-full font-mono text-xs" />
						</label>
					</div>
					<label class="block space-y-1">
						<span>Auto-Reply Subject</span>
						<input type="text" bind:value={oooSubject} class="vp-input w-full" />
					</label>
					<label class="block space-y-1">
						<span>Auto-Reply Message</span>
						<textarea rows="3" bind:value={oooBody} class="vp-input w-full"></textarea>
					</label>
					<div class="flex justify-end">
						<button type="submit" class="vp-btn vp-btn-primary text-xs" disabled={savingOoo}>
							<Save size={12} />
							{savingOoo ? 'Saving…' : 'Save Auto-Responder'}
						</button>
					</div>
				</form>

				<!-- Sieve Filter Rules Section -->
				<div class="space-y-2.5">
					<h4 class="font-semibold">Sieve Mail Filter Rules ({sieveRules.length})</h4>
					<form onsubmit={handleAddSieveRule} class="grid grid-cols-1 gap-2 sm:grid-cols-5">
						<input type="text" required bind:value={newRuleName} placeholder="Rule name" class="vp-input font-mono text-xs" />
						<select bind:value={newRuleField} class="vp-input font-mono text-xs">
							<option value="subject">Subject contains</option>
							<option value="from">From contains</option>
							<option value="to">To contains</option>
							<option value="header">X-Spam-Flag</option>
						</select>
						<input type="text" required bind:value={newRuleValue} placeholder="Invoice" class="vp-input font-mono text-xs" />
						<select bind:value={newRuleAction} class="vp-input font-mono text-xs">
							<option value="move">Move to folder</option>
							<option value="flag">Star / Flag</option>
							<option value="redirect">Forward copy</option>
							<option value="discard">Discard</option>
						</select>
						<div class="flex gap-1.5">
							{#if newRuleAction === 'move' || newRuleAction === 'redirect'}
								<input
									type="text"
									bind:value={newRuleTarget}
									placeholder={newRuleAction === 'move' ? 'Archive' : 'copy@domain.test'}
									class="vp-input min-w-0 flex-1 font-mono text-xs"
								/>
							{/if}
							<button type="submit" class="vp-btn vp-btn-secondary shrink-0 px-2.5 text-xs">
								<Plus size={12} />
								Add
							</button>
						</div>
					</form>

					{#if sieveRules.length > 0}
						<ul class="divide-y rounded-lg border" style="border-color: var(--border-subtle);">
							{#each sieveRules as rule (rule.id)}
								<li class="flex items-center justify-between gap-2 px-3 py-2">
									<div>
										<span class="font-semibold">{rule.name}</span>
										<span class="ml-2 font-mono text-[11px]" style="color: var(--text-secondary);">
											if {rule.matchField} contains "{rule.matchValue}" → {rule.action} {rule.target}
										</span>
									</div>
									<button
										type="button"
										class="vp-btn vp-btn-ghost p-1"
										style="color: var(--danger);"
										aria-label="Delete Sieve rule {rule.name}"
										onclick={() => void handleDeleteSieveRule(rule.id)}
									>
										<Trash2 size={13} />
									</button>
								</li>
							{/each}
						</ul>
					{/if}
				</div>

				{#if sievePreview}
					<div class="space-y-1">
						<span class="font-medium" style="color: var(--text-secondary);">Generated .dovecot.sieve</span>
						<pre
							class="max-h-36 overflow-auto rounded-lg border p-3 font-mono text-[11px]"
							style="background: var(--bg-terminal); color: #e4e4e7; border-color: #27272a; color-scheme: dark;"
						>{sievePreview}</pre>
					</div>
				{/if}
			</div>
		{/if}
		{#snippet footer()}
			<button type="button" class="vp-btn vp-btn-primary" onclick={() => (sieveTarget = null)}>
				Done
			</button>
		{/snippet}
	</Modal>

	<!-- One-Time Zero-Access Recovery Key & Mailbox Credentials Modal -->
	<Modal
		open={createdMailboxCreds !== null}
		title="Zero-Access Mailbox Provisioned"
		subtitle={createdMailboxCreds ? `${createdMailboxCreds.address} · EC P-256 Encrypted at Rest` : undefined}
		onclose={() => (createdMailboxCreds = null)}
	>
		{#if createdMailboxCreds}
			<div class="space-y-3.5 text-xs">
				<p style="color: var(--text-secondary);">
					Share these one-time secrets securely with the mailbox owner. Neither the plaintext password
					nor the Recovery Key is ever stored on disk or displayed again.
				</p>

				{#if createdMailboxCreds.generatedPassword}
					<div class="space-y-1">
						<span class="font-semibold">Initial Mailbox Password</span>
						<div
							class="flex items-center justify-between gap-2 rounded-lg border px-3 py-2 font-mono text-xs"
							style="background: var(--bg-surface-subtle); border-color: var(--border-subtle);"
						>
							<span class="select-all break-all font-semibold">{createdMailboxCreds.generatedPassword}</span>
							<button
								type="button"
								class="vp-btn vp-btn-secondary px-2 py-1 text-xs shrink-0"
								onclick={() =>
									createdMailboxCreds?.generatedPassword &&
									void copyText(createdMailboxCreds.generatedPassword, 'Mailbox password')}
							>
								<Copy size={12} />
								Copy
							</button>
						</div>
					</div>
				{/if}

				{#if createdMailboxCreds.recoveryKey}
					<div
						class="rounded-xl border p-3.5 space-y-2"
						style="background: var(--ok-soft); border-color: color-mix(in srgb, var(--ok) 30%, transparent);"
					>
						<p class="font-semibold" style="color: var(--ok);">
							120-Bit Zero-Access Recovery Key (Save Offline)
						</p>
						<p style="color: var(--text-secondary);">
							If the user forgets their mailbox password, this key is the <strong>only</strong> way to
							unlock their encrypted emails at <code class="font-mono">/webmail</code>.
						</p>
						<div
							class="flex items-center justify-between gap-2 rounded-lg border px-3 py-2 font-mono text-xs"
							style="background: var(--bg-surface); border-color: var(--border-subtle);"
						>
							<span class="select-all break-all font-semibold">{createdMailboxCreds.recoveryKey}</span>
							<button
								type="button"
								class="vp-btn vp-btn-secondary px-2 py-1 text-xs shrink-0"
								onclick={() =>
									createdMailboxCreds?.recoveryKey &&
									void copyText(createdMailboxCreds.recoveryKey, 'Recovery Key')}
							>
								<Copy size={12} />
								Copy
							</button>
						</div>
					</div>
				{/if}
			</div>
		{/if}
		{#snippet footer()}
			{#if createdMailboxCreds}
				<a
					href="/webmail?email={encodeURIComponent(createdMailboxCreds.address)}"
					class="vp-btn vp-btn-secondary"
				>
					<ExternalLink size={13} />
					Open /webmail
				</a>
			{/if}
			<button
				type="button"
				class="vp-btn vp-btn-primary"
				onclick={() => (createdMailboxCreds = null)}
			>
				I Have Saved These Keys
			</button>
		{/snippet}
	</Modal>
{/if}
