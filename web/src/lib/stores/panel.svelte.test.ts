import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { panelStore } from './panel.svelte';

describe('panelStore — multi-server & plugin lifecycle', () => {
	beforeEach(() => {
		vi.useFakeTimers();
		localStorage.clear();
		panelStore.init();
		panelStore.resetDemoState();
	});

	afterEach(() => {
		vi.useRealTimers();
	});

	it('loads 4 VPS nodes with isolated per-node plugin states including an All-In-One node', () => {
		expect(panelStore.servers.length).toBe(4);
		expect(panelStore.activeServerId).toBe('srv-jkt-01');
		expect(panelStore.system.coreBinaryMb).toBeLessThan(15);
		expect(panelStore.activePlugins.map((p) => p.id)).toEqual(['nginx-proxy']);

		// Switch to All-In-One Showcase node (all 11 plugins installed & active)
		panelStore.selectServer('srv-full-04');
		expect(panelStore.system.hostname).toBe('allinone-jkt-04.vpanel.dev');
		expect(panelStore.activePlugins.length).toBe(12);

		// Switch to Singapore Mail & DNS node
		panelStore.selectServer('srv-sgp-02');
		expect(panelStore.system.hostname).toBe('edge-sgp-02.vpanel.dev');
		expect(panelStore.activePlugins.map((p) => p.id)).toEqual(['mail-suite', 'powerdns']);

		// Switch to Frankfurt DB node
		panelStore.selectServer('srv-fra-03');
		expect(panelStore.system.hostname).toBe('db-fra-03.vpanel.dev');
		expect(panelStore.activePlugins.map((p) => p.id)).toEqual(['postgres-db', 's3-backup']);
	});

	it('can add and remove remote VPS nodes with zero plugins installed by default', () => {
		const node = panelStore.addServer({
			name: 'Tokyo Edge',
			hostname: 'edge-tyo-04.vpanel.dev',
			ipv4: '139.162.88.24',
			region: 'Tokyo (jp-tyo-1)',
			os: 'Ubuntu 24.04.2 LTS',
			connectionMode: 'mtls-agent'
		});

		expect(panelStore.servers.length).toBe(5);
		expect(panelStore.activeServerId).toBe(node.id);
		expect(panelStore.installedPlugins.length).toBe(0);

		panelStore.removeServer(node.id);
		expect(panelStore.servers.length).toBe(4);
		expect(panelStore.activeServerId).toBe('srv-jkt-01');
	});

	it('installs Mail Server Suite on active node, registers systemd & firewall, then uninstalls cleanly', async () => {
		const installPromise = panelStore.installPlugin('mail-suite');
		await vi.runAllTimersAsync();
		await installPromise;

		const mail = panelStore.getPlugin('mail-suite');
		expect(mail?.status).toBe('installed');
		expect(mail?.enabled).toBe(true);
		expect(panelStore.services.some((s) => s.managedByPlugin === 'mail-suite')).toBe(true);
		expect(panelStore.firewallRules.some((r) => r.managedByPlugin === 'mail-suite')).toBe(true);

		const initialRows = mail!.workspace.rows.length;
		panelStore.addPluginResourceRow('mail-suite', 'support@vpanel.dev');
		expect(panelStore.getPlugin('mail-suite')?.workspace.rows.length).toBe(initialRows + 1);

		const uninstallPromise = panelStore.uninstallPlugin('mail-suite');
		await vi.runAllTimersAsync();
		await uninstallPromise;

		expect(panelStore.getPlugin('mail-suite')?.status).toBe('available');
		expect(panelStore.services.some((s) => s.managedByPlugin === 'mail-suite')).toBe(false);
		expect(panelStore.firewallRules.some((r) => r.managedByPlugin === 'mail-suite')).toBe(false);
	});

	it('updates nginx-proxy atomically, supports 1-click rollback, and supports core CRUD operations', async () => {
		expect(panelStore.getPlugin('nginx-proxy')?.version).toBe('1.3.0');
		const updatePromise = panelStore.updatePlugin('nginx-proxy');
		await vi.runAllTimersAsync();
		await updatePromise;

		expect(panelStore.getPlugin('nginx-proxy')?.version).toBe('1.4.0');
		expect(panelStore.getPlugin('nginx-proxy')?.previousVersion).toBe('1.3.0');
		expect(panelStore.updatesAvailableCount).toBe(0);

		const rollbackPromise = panelStore.rollbackPlugin('nginx-proxy');
		await vi.runAllTimersAsync();
		await rollbackPromise;

		expect(panelStore.getPlugin('nginx-proxy')?.version).toBe('1.3.0');
		expect(panelStore.getPlugin('nginx-proxy')?.previousVersion).toBeUndefined();
		expect(panelStore.updatesAvailableCount).toBe(1);

		const cronBefore = panelStore.cronJobs.length;
		panelStore.addCronJob({
			name: 'Nightly Verify',
			schedule: '0 4 * * *',
			humanSchedule: 'Daily 04:00',
			command: '/usr/local/bin/verify.sh',
			user: 'root',
			enabled: true
		});
		expect(panelStore.cronJobs.length).toBe(cronBefore + 1);

		panelStore.createFileOrDir('/etc/vpanel', 'test.toml', 'file', 'enabled = true');
		expect(panelStore.files.some((f) => f.path === '/etc/vpanel/test.toml')).toBe(true);
	});

	it('audits host & plugin security live and raises score when applying enterprise baseline', () => {
		panelStore.selectServer('srv-full-04');
		const beforeScore = panelStore.securityAudit.score;
		expect(panelStore.securityAudit.criticalCount).toBeGreaterThan(0);

		// Exposing Redis publicly immediately drops security score
		panelStore.updateRedisConfig({ bindLocalhostOnly: false });
		expect(panelStore.securityAudit.checks.find((c) => c.id === 'plugin-redis')?.passed).toBe(false);

		// Applying Enterprise Security Baseline hardens host + Redis + all auto-fixable items
		panelStore.applyEnterpriseSecurityBaseline();
		expect(panelStore.securityAudit.score).toBeGreaterThan(beforeScore);
		expect(panelStore.securityAudit.checks.find((c) => c.id === 'plugin-redis')?.passed).toBe(true);

		// Docker image with Critical CVE is flagged until patched explicitly
		expect(
			panelStore.securityAudit.checks.find((c) => c.id === 'plugin-docker-images')?.passed
		).toBe(false);
		panelStore.patchDockerImage('img-3');
		expect(
			panelStore.securityAudit.checks.find((c) => c.id === 'plugin-docker-images')?.passed
		).toBe(true);
		expect(panelStore.securityAudit.criticalCount).toBe(0);
	});

	it('manages enterprise core features: API tokens, sessions, OS CVE patches, alerts, and chmod', () => {
		const res = panelStore.createApiToken({
			name: 'Terraform CI',
			scopes: ['metrics:read', 'docker:deploy'],
			expiresDays: 90
		});
		expect(res?.secret).toMatch(/^vp_live_/);
		expect(panelStore.apiTokens.some((t) => t.name === 'Terraform CI')).toBe(true);

		const sesBefore = panelStore.sessions.length;
		panelStore.revokeSession('ses-2');
		expect(panelStore.sessions.length).toBe(sesBefore - 1);

		expect(panelStore.pendingSecurityOsUpdatesCount).toBeGreaterThan(0);
		panelStore.applyOsSecurityUpdates(true);
		expect(panelStore.pendingSecurityOsUpdatesCount).toBe(0);

		panelStore.updateFilePermissions('/etc/vpanel/config.toml', '-rw-------', 'root:root');
		expect(
			panelStore.files.find((f) => f.path === '/etc/vpanel/config.toml')?.permissions
		).toBe('-rw-------');

		panelStore.addAlertChannel({
			name: 'WhatsApp SRE',
			type: 'whatsapp',
			gateway: 'waha',
			target: '6281299990000',
			events: ['server.offline']
		});
		expect(
			panelStore.alertChannels.some((c) => c.name === 'WhatsApp SRE' && c.type === 'whatsapp')
		).toBe(true);

		panelStore.addFtpAccount({
			username: 'sftp_dev',
			protocol: 'sftp-chroot',
			rootDirectory: '/var/www/app',
			access: 'read-write',
			quotaGb: 5
		});
		expect(panelStore.ftpAccounts.some((f) => f.username === 'sftp_dev')).toBe(true);

		const wh = panelStore.addDeployWebhook({
			name: 'GitHub Web Deploy',
			source: 'github',
			targetType: 'docker',
			targetName: 'api-gateway',
			branch: 'main'
		});
		expect(wh?.secret).toMatch(/^whsec_/);
		panelStore.triggerDeployWebhookTest(wh!.webhook.id);
		expect(
			panelStore.deployWebhooks.find((w) => w.id === wh!.webhook.id)?.deliveries.length
		).toBe(1);
	});

	it('provisions cPanel/CyberPanel hosting plugins: MariaDB, WordPress/PHP, and Multi-Tenant WHM accounts', async () => {
		panelStore.selectServer('srv-full-04');

		panelStore.addMariaDbDatabase({ name: 'wp_demo', username: 'wp_demo_u' });
		expect(panelStore.mariadb.databases.some((d) => d.name === 'wp_demo')).toBe(true);

		const installed = await panelStore.installPhpWpSite({
			domain: 'demo.brand.id',
			type: 'wordpress',
			phpVersion: '8.4',
			cacheMode: 'lscache'
		});
		const site = installed?.site;
		expect(site?.domain).toBe('demo.brand.id');
		panelStore.createWpStaging(site!.id);
		expect(panelStore.phpWp.sites.find((s) => s.id === site!.id)?.stagingDomain).toBe(
			'staging.demo.brand.id'
		);

		const tenant = panelStore.addHostingTenant({
			username: 'agency_client',
			ownerEmail: 'ops@client.id',
			primaryDomain: 'client.id',
			packageId: 'pkg-business',
			isReseller: true
		});
		expect(panelStore.hosting.tenants.some((t) => t.username === 'agency_client')).toBe(true);
		panelStore.addTenantAddonDomain(tenant!.id, 'shop.client.id');
		expect(
			panelStore.hosting.tenants.find((t) => t.id === tenant!.id)?.addonDomains
		).toContain('shop.client.id');
		panelStore.suspendHostingTenant(tenant!.id, 'Overdue invoice');
		expect(panelStore.hosting.tenants.find((t) => t.id === tenant!.id)?.status).toBe('suspended');
		panelStore.backupHostingTenant(tenant!.id);
		expect(panelStore.hosting.tenants.find((t) => t.id === tenant!.id)?.lastBackupArchive).toMatch(
			/\.tar\.zst/
		);
		const rotated = panelStore.rotateHostingBillingKey();
		expect(rotated).toMatch(/^vp_whm_/);

		// Core System Mailer: disabled -> manual fallback link; enabled -> direct email delivery
		expect(panelStore.isSystemMailerReady()).toBe(false);
		const manualReset = panelStore.resetHostingTenantPassword(tenant!.id);
		expect(manualReset?.delivery).toBe('manual-link');

		panelStore.updateSystemMailer({ mode: 'local-mail-plugin' });
		expect(panelStore.isSystemMailerReady()).toBe(true);
		const emailReset = panelStore.resetHostingTenantPassword(tenant!.id);
		expect(emailReset?.delivery).toBe('email');
		expect(emailReset?.resetUrl).toContain(':2083/portal/login');

		// Port separation guard: Admin port (8443) and Customer Hosting Portal port (2083) cannot collide
		panelStore.updateSettings({ customerPortalPort: 8443 });
		expect(panelStore.settings.customerPortalPort).toBe(2083);
	});
});
