import { expect, test } from '@playwright/test';

const CORE_ROUTES = [
	{ path: '/', heading: 'Overview' },
	{ path: '/servers', heading: 'Servers' },
	{ path: '/plugins', heading: 'Plugin Store' },
	{ path: '/terminal', heading: 'Web Terminal' },
	{ path: '/services', heading: 'Services (systemd)' },
	{ path: '/files', heading: 'File Manager' },
	{ path: '/cron', heading: 'Cron Jobs' },
	{ path: '/users', heading: 'Users & SSH' },
	{ path: '/firewall', heading: 'Firewall' },
	{ path: '/security', heading: 'Security Audit' },
	{ path: '/audit', heading: 'Audit Logs' },
	{ path: '/settings/general', heading: 'Settings' },
	{ path: '/settings/appearance', heading: 'Settings' },
	{ path: '/settings/plugins', heading: 'Settings' },
	{ path: '/settings/notifications', heading: 'Settings' },
	{ path: '/settings/webhooks', heading: 'Settings' },
	{ path: '/settings/advanced', heading: 'Settings' }
];

test.describe('vPanel WebUI — E2E & Smoke Suite', () => {
	test.beforeEach(async ({ page }) => {
		await page.addInitScript(() => {
			(window as unknown as { __VPANEL_FORCE_MOCK__?: boolean }).__VPANEL_FORCE_MOCK__ = true;
		});
	});

	test('all core & categorized settings routes load in English with zero console or 404 errors', async ({
		page
	}) => {
		const errors: string[] = [];
		page.on('pageerror', (err) => errors.push(`pageerror: ${err.message}`));
		page.on('console', (msg) => {
			if (msg.type() === 'error') errors.push(`console.error: ${msg.text()}`);
		});
		page.on('response', (res) => {
			if (res.status() >= 400) errors.push(`http ${res.status()}: ${res.url()}`);
		});

		for (const route of CORE_ROUTES) {
			await page.goto(route.path);
			await expect(page.locator('header h1')).toHaveText(route.heading);
		}

		// Topbar should stay clean (no language button or plugins update shortcut in header)
		await expect(page.locator('header').getByRole('button', { name: /language/i })).toHaveCount(0);
		await expect(page.locator('header').getByRole('link', { name: /Plugins/i })).toHaveCount(0);

		expect(errors).toEqual([]);
	});

	test('multi-server fleet: switch active VPS node and connect a new node', async ({ page }) => {
		await page.goto('/servers');
		await page.evaluate(() => localStorage.clear());
		await page.reload();

		await expect(page.getByRole('heading', { name: 'Jakarta Web Primary' })).toBeVisible();
		await expect(
			page.getByRole('heading', { name: 'All-In-One Showcase (All Plugins)' })
		).toBeVisible();
		await expect(page.getByRole('heading', { name: 'Singapore Mail & DNS' })).toBeVisible();
		await expect(page.getByRole('heading', { name: 'Frankfurt DB Cluster' })).toBeVisible();

		// Switch to All-In-One Showcase node and verify all 11 plugins appear in Sidebar
		await page.getByLabel('Active server').selectOption('srv-full-04');
		await expect(page.locator('header')).toContainText('allinone-jkt-04.vpanel.dev');
		await expect(page.locator('aside')).toContainText('Active Plugins (13)');

		// Switch via sidebar server switcher to Singapore node (has Mail Server & DNS active)
		await page.getByLabel('Active server').selectOption('srv-sgp-02');
		await expect(page.locator('header')).toContainText('edge-sgp-02.vpanel.dev');
		await expect(page.locator('aside nav a', { hasText: 'Mail Server' })).toBeVisible();
		await expect(page.locator('aside nav a', { hasText: 'DNS Server' })).toBeVisible();

		// Connect a new VPS node via Add Server modal
		await page.getByRole('button', { name: /Add Server/i }).click();
		const dialog = page.locator('dialog[open]');
		await expect(dialog).toBeVisible();
		await dialog.getByLabel('Display Name').fill('Tokyo Edge Node');
		await dialog.getByLabel('Hostname / FQDN').fill('edge-tyo-04.vpanel.dev');
		await dialog.getByLabel('IPv4 Address').fill('139.162.88.24');
		await dialog.getByRole('button', { name: /Connect Server/i }).click();

		await expect(page.getByRole('heading', { name: 'Tokyo Edge Node' })).toBeVisible();
		await expect(page.locator('header')).toContainText('edge-tyo-04.vpanel.dev');
	});

	test('full plugin flow: install Mail Server -> Sidebar & Workspace -> add mailbox -> uninstall', async ({
		page
	}) => {
		await page.goto('/plugins');
		await page.evaluate(() => localStorage.clear());
		await page.reload();

		const searchInput = page.getByLabel('Search plugins');
		const paddingLeft = await searchInput.evaluate((el) =>
			parseFloat(getComputedStyle(el).paddingLeft)
		);
		expect(paddingLeft).toBeGreaterThanOrEqual(34);

		await searchInput.fill('mail');
		await expect(page.getByText('Mail Server Suite')).toBeVisible();

		await page.getByRole('button', { name: 'Install' }).click();
		const dialog = page.locator('dialog[open]');
		await expect(dialog).toBeVisible();
		await expect(dialog).toContainText('postfix.service');

		await dialog.getByRole('button', { name: /Approve & Install/i }).click();

		const sidebarMailLink = page.locator('aside nav a', { hasText: 'Mail Server' });
		await expect(sidebarMailLink).toBeVisible({ timeout: 8000 });

		await sidebarMailLink.click();
		await expect(page).toHaveURL(/\/plugins\/mail-suite$/);
		await expect(
			page.getByRole('heading', { name: 'Mail Server Suite', level: 2 })
		).toBeVisible();

		// Restart plugin button inside workspace
		await page.getByRole('button', { name: /^Restart$/i }).click();
		await expect(page.getByRole('status').first()).toContainText(/restarted/i);

		// Enterprise Mail Server Flow: 1. Add Mail Domain -> Auto drill-down into /domains/mailtest.id -> Verify DNS -> Add Mailbox
		await page.getByRole('button', { name: /Add Mail Domain/i }).click();
		const addDomainDialog = page.locator('dialog[open]');
		await expect(addDomainDialog).toBeVisible();
		await addDomainDialog.getByPlaceholder('company.com').fill('mailtest.id');
		await addDomainDialog.getByRole('button', { name: /Add Domain & Setup DNS/i }).click();

		// Automatically navigated into per-domain drill-down page with DNS & DKIM tab
		await expect(page).toHaveURL(/\/plugins\/mail-suite\/domains\/mailtest\.id/);
		await expect(page.getByText('DKIM Key Management')).toBeVisible();
		await page.getByRole('button', { name: /Verify DNS Records/i }).click();
		await expect(page.getByText('DNS 4/4 Verified')).toBeVisible();

		// Switch to Mailboxes tab inside mailtest.id (auto-scoped to @mailtest.id!)
		await page.getByRole('tab', { name: /Mailboxes/i }).click();
		await page.getByRole('button', { name: /Add Mailbox/i }).click();
		const addMailboxDialog = page.locator('dialog[open]');
		await expect(addMailboxDialog).toBeVisible();
		await addMailboxDialog.getByLabel('Mailbox username').fill('sales');
		await addMailboxDialog.getByLabel('Initial Password').fill('Sup3rSecr3t!');
		await addMailboxDialog.getByRole('button', { name: /Create Mailbox/i }).click();
		// One-time Zero-Access Recovery Key modal appears after mailbox provisioning
		const recoveryDialog = page.locator('dialog[open]');
		await expect(recoveryDialog).toContainText('VPMAIL-');
		await recoveryDialog.getByRole('button', { name: /I Have Saved These Keys/i }).click();
		await expect(page.getByRole('rowheader', { name: 'sales@mailtest.id' })).toBeVisible();

		// Verify left-side global Mail Server sub-routes load cleanly
		const mailNav = page.getByRole('navigation', { name: 'Mail server navigation' });
		await mailNav.getByRole('link', { name: /Anti-Spam/i }).click();
		await expect(page.getByText('Rspamd Anti-Spam & Malware Protection')).toBeVisible();
		await mailNav.getByRole('link', { name: /SMTP & Security/i }).click();
		await expect(page.getByText('Transport Security & Protocol Limits')).toBeVisible();
		await mailNav.getByRole('link', { name: /Mail Queue/i }).click();
		await expect(page.getByText('Postfix Mail Queue')).toBeVisible();
		await mailNav.getByRole('link', { name: /Mail Logs/i }).click();
		await expect(page.getByText('Mail Server Logs')).toBeVisible();

		await page.goto('/');
		await expect(page.getByRole('link', { name: /Mail Server/i }).first()).toBeVisible();

		await page.goto('/plugins/mail-suite');
		await page.getByRole('button', { name: /Uninstall/i }).click();
		// Crucial action requires Hold-to-Confirm: quick click must NOT uninstall!
		const uninstallDialog = page.locator('dialog[open]');
		await expect(uninstallDialog).toContainText('Crucial Action');
		const holdUninstallBtn = uninstallDialog.getByRole('button', { name: /Hold to Uninstall/i });
		await holdUninstallBtn.click();
		await expect(uninstallDialog).toContainText(/Released too early/i);
		// Press and hold for ~2s to complete uninstall
		const box = await holdUninstallBtn.boundingBox();
		expect(box).not.toBeNull();
		await page.mouse.move(box!.x + box!.width / 2, box!.y + box!.height / 2);
		await page.mouse.down();
		await page.waitForTimeout(2000);
		await page.mouse.up();
		await expect(page).toHaveURL(/\/plugins$/);
		await expect(page.locator('aside nav a', { hasText: 'Mail Server' })).toHaveCount(0);
	});

	test('settings categorized routes, i18n switch (EN <-> ID), theme switch, and terminal', async ({
		page
	}) => {
		await page.goto('/terminal');
		const input = page.getByLabel('Terminal command input');
		await input.fill('vpanel servers');
		await input.press('Enter');
		await expect(page.locator('section[aria-label="Console Terminal"]')).toContainText(
			'edge-sgp-02.vpanel.dev'
		);

		// /settings redirects to /settings/general with left category navigation & Core Self-Update card
		await page.goto('/settings');
		await expect(page).toHaveURL(/\/settings\/general$/);
		await expect(page.getByText('vPanel Core Updates')).toBeVisible();
		await page.getByRole('button', { name: /Check for Updates/i }).click();
		await expect(page.getByText('Up to date', { exact: true })).toBeVisible();

		// Switch to Appearance & Language sub-route
		await page
			.getByRole('navigation', { name: 'Settings categories' })
			.getByRole('link', { name: /Appearance & Language/i })
			.click();
		await expect(page).toHaveURL(/\/settings\/appearance$/);

		// Switch language from default English to Indonesian
		await page.getByRole('radio', { name: /Bahasa Indonesia/i }).click();
		await expect(page.locator('html')).toHaveAttribute('lang', 'id');
		await expect(page.locator('header h1')).toHaveText('Pengaturan');

		// Switch back to English
		await page.getByRole('radio', { name: /English/i }).click();
		await expect(page.locator('html')).toHaveAttribute('lang', 'en');
		await expect(page.locator('header h1')).toHaveText('Settings');

		// Theme 3-state color-scheme control
		await page.getByRole('radio', { name: /Crisp light interface/i }).click();
		await expect(page.locator('meta[name="color-scheme"]')).toHaveAttribute('content', 'light');
		await page.getByRole('radio', { name: /Follow OS preference/i }).click();
		await expect(page.locator('meta[name="color-scheme"]')).toHaveAttribute(
			'content',
			'light dark'
		);
	});

	test('sidebar toggle works on both desktop and mobile viewports', async ({ page }) => {
		// Desktop collapse & expand
		await page.setViewportSize({ width: 1280, height: 800 });
		await page.goto('/');
		await page.evaluate(() => localStorage.removeItem('vpanel:sidebar-open'));
		await page.reload();

		const desktopAside = page.locator('aside').first();
		expect(await desktopAside.evaluate((el) => el.getBoundingClientRect().width)).toBeGreaterThan(
			200
		);

		// Collapse into mini icon-rail (~64px) and verify hover tooltip appears cleanly
		await page.getByRole('button', { name: 'Toggle sidebar' }).click();
		await expect
			.poll(() => desktopAside.evaluate((el) => Math.round(el.getBoundingClientRect().width)))
			.toBe(64);
		const miniPluginLink = desktopAside.getByRole('link', { name: 'Plugin Store' });
		await expect(miniPluginLink).toBeVisible();
		await miniPluginLink.hover();
		await expect(page.getByRole('tooltip')).toContainText('Plugin Store');

		// Expand back to full width
		await page.getByRole('button', { name: 'Toggle sidebar' }).click();
		await expect
			.poll(() => desktopAside.evaluate((el) => Math.round(el.getBoundingClientRect().width)))
			.toBeGreaterThan(200);

		// Mobile drawer open & navigate
		await page.setViewportSize({ width: 390, height: 844 });
		await page.goto('/');

		await page.getByRole('button', { name: 'Toggle sidebar' }).click();
		const mobileNavLink = page.getByRole('link', { name: 'Plugin Store' });
		await expect(mobileNavLink).toBeVisible();

		await mobileNavLink.click();
		await expect(page).toHaveURL(/\/plugins$/);
		await expect(page.locator('header h1')).toHaveText('Plugin Store');
	});

	test('enterprise plugin workspaces: Nginx, PostgreSQL, and Docker drill-down & sub-routes', async ({
		page
	}) => {
		await page.goto('/');
		await page.evaluate(() => localStorage.clear());
		await page.reload();

		// Switch to All-In-One Showcase node where Nginx, PostgreSQL, and Docker are active
		await page.getByLabel('Active server').selectOption('srv-full-04');
		await expect(page.locator('aside')).toContainText('Active Plugins (13)');

		// 1. Nginx & Auto-SSL
		await page.goto('/plugins/nginx-proxy');
		await page.getByRole('button', { name: /Add Site/i }).click();
		const nginxDialog = page.locator('dialog[open]');
		await nginxDialog.getByPlaceholder('shop.example.com').fill('shop.example.com');
		await nginxDialog.getByRole('button', { name: /Deploy Site/i }).click();
		await expect(page).toHaveURL(/\/plugins\/nginx-proxy\/sites\/shop\.example\.com$/);
		await page.getByRole('button', { name: /Test Config/i }).click();
		await page
			.getByRole('navigation', { name: 'Nginx proxy navigation' })
			.getByRole('link', { name: /SSL Certificates/i })
			.click();
		await expect(page.getByText('SSL / TLS Certificates (ACME)')).toBeVisible();

		// 2. PostgreSQL Studio
		await page.goto('/plugins/postgres-db');
		await page.getByRole('button', { name: /Create Database/i }).click();
		const pgDialog = page.locator('dialog[open]');
		await pgDialog.getByPlaceholder('analytics_prod').fill('analytics_db');
		await pgDialog.getByRole('button', { name: /Create Database/i }).click();
		await expect(page).toHaveURL(/\/plugins\/postgres-db\/databases\/analytics_db$/);
		await page.getByRole('button', { name: /Create Backup Dump/i }).click();
		await page
			.getByRole('navigation', { name: 'PostgreSQL navigation' })
			.getByRole('link', { name: /Auto-Tuning/i })
			.click();
		await expect(page.getByText(/Auto-Performance Tuning/i)).toBeVisible();

		// 3. Docker & Compose
		await page.goto('/plugins/docker-engine');
		await page.getByRole('button', { name: /Deploy Container/i }).click();
		const dockerDialog = page.locator('dialog[open]');
		await dockerDialog.getByPlaceholder('my-web-app').fill('demo-api');
		await dockerDialog.getByRole('button', { name: /Deploy Container/i }).click();
		await expect(page).toHaveURL(/\/plugins\/docker-engine\/containers\/demo-api$/);
		const dockerNav = page.getByRole('navigation', { name: 'Docker navigation' });
		await dockerNav.getByRole('link', { name: /Compose Stacks/i }).click();
		await expect(page.getByText('Docker Compose Stacks')).toBeVisible();
		await dockerNav.getByRole('link', { name: /Daemon Hardening/i }).click();
		await expect(page.getByText(/Docker Daemon Hardening/i)).toBeVisible();
	});

	test('enterprise plugin workspaces: PowerDNS, S3 Backup, Redis, and Fail2Ban flows', async ({
		page
	}) => {
		const errors: string[] = [];
		page.on('pageerror', (err) => errors.push(`pageerror: ${err.message}`));
		page.on('console', (msg) => {
			if (msg.type() === 'error') errors.push(`console.error: ${msg.text()}`);
		});

		await page.goto('/');
		await page.evaluate(() => localStorage.clear());
		await page.reload();

		// Switch to All-In-One Showcase node where all 11 plugins are active
		await page.getByLabel('Active server').selectOption('srv-full-04');
		await expect(page.locator('aside')).toContainText('Active Plugins (13)');

		// 1. PowerDNS Authoritative: add zone -> auto drill-down -> add A record -> check DNSSEC
		await page.goto('/plugins/powerdns');
		await page.getByRole('button', { name: /Add DNS Zone/i }).click();
		const dnsDialog = page.locator('dialog[open]');
		await dnsDialog.getByPlaceholder('example.id').fill('dnsdemo.id');
		await dnsDialog.getByRole('button', { name: /Create Zone/i }).click();
		await expect(page).toHaveURL(/\/plugins\/powerdns\/zones\/dnsdemo\.id$/);

		await page.getByRole('button', { name: /Add Record/i }).click();
		const recDialog = page.locator('dialog[open]');
		await recDialog.getByPlaceholder('@ or api').fill('api');
		await recDialog.locator('input[placeholder]').nth(1).fill('203.0.113.10');
		await recDialog.getByRole('button', { name: /Save Record/i }).click();
		await expect(page.getByText('203.0.113.10')).toBeVisible();

		await page
			.getByRole('navigation', { name: 'PowerDNS navigation' })
			.getByRole('link', { name: /DNSSEC/i })
			.click();
		await expect(page).toHaveURL(/\/plugins\/powerdns\/dnssec$/);

		// 2. S3 / R2 Cloud Backup: run backup policy -> check snapshots & vault
		await page.goto('/plugins/s3-backup');
		await page.getByRole('button', { name: /Run Now/i }).first().click();
		const backupNav = page.getByRole('navigation', { name: 'Cloud backup navigation' });
		await backupNav.getByRole('link', { name: /Snapshots & Restore/i }).click();
		await expect(page).toHaveURL(/\/plugins\/s3-backup\/snapshots$/);
		await backupNav.getByRole('link', { name: /Encryption Vault/i }).click();
		await expect(page).toHaveURL(/\/plugins\/s3-backup\/vault$/);

		// 3. Redis In-Memory Cache: check overview -> add ACL user -> switch persistence
		await page.goto('/plugins/redis-cache');
		await expect(page.getByText('Memory Guard & Eviction Strategy')).toBeVisible();
		const redisNav = page.getByRole('navigation', { name: 'Redis Cache sections' });
		await redisNav.getByRole('link', { name: /ACL Users/i }).click();
		await page.getByRole('button', { name: /Add ACL User/i }).click();
		const aclDialog = page.locator('dialog[open]');
		await aclDialog.getByLabel('Username').fill('shop_cache');
		await aclDialog.getByLabel('Allowed Key Pattern').fill('~shop:*');
		await aclDialog.getByRole('button', { name: /Create ACL User/i }).click();
		await expect(page.getByRole('rowheader', { name: 'shop_cache' })).toBeVisible();
		await redisNav.getByRole('link', { name: /Persistence/i }).click();
		await expect(page.getByText('Disk Persistence Profile')).toBeVisible();

		// 4. Fail2Ban Intrusion Shield: check jails -> ban IP -> unban IP -> allowlist
		await page.goto('/plugins/fail2ban-shield');
		await expect(page.getByText('One-Click Security Posture')).toBeVisible();
		const f2bNav = page.getByRole('navigation', { name: 'Fail2Ban Shield sections' });
		await f2bNav.getByRole('link', { name: /Banned IPs/i }).click();
		await page.getByRole('button', { name: /Ban IP Manually/i }).click();
		const banDialog = page.locator('dialog[open]');
		await banDialog.getByLabel('Target IP Address').fill('203.0.113.77');
		await banDialog.getByRole('button', { name: /Ban IP Now/i }).click();
		const bannedRow = page.locator('tr', { hasText: '203.0.113.77' });
		await expect(bannedRow).toBeVisible();
		await bannedRow.getByRole('button', { name: /Unban/i }).click();
		const unbanDialog = page.locator('dialog[open]');
		await expect(unbanDialog).toContainText('Unban IP Address?');
		await unbanDialog.getByRole('button', { name: /^Unban IP$/i }).click();
		await expect(page.locator('tr', { hasText: '203.0.113.77' })).toHaveCount(0);

		await f2bNav.getByRole('link', { name: /Trusted Allowlist/i }).click();
		await expect(page.getByText('Trusted Allowlist (ignoreip)')).toBeVisible();
		await f2bNav.getByRole('link', { name: /Ban Logs/i }).click();
		await expect(page.getByText('Fail2Ban Action Stream')).toBeVisible();

		expect(errors).toEqual([]);
	});

	test('enterprise atomic plugin update: Review Modal, Permission Diff Guard, and 1-click Rollback', async ({
		page
	}) => {
		await page.goto('/plugins');
		await page.evaluate(() => localStorage.clear());
		await page.reload();

		// Switch to All-In-One Showcase node where both Nginx (0 new perms) and Mail Server (+perms) have updates
		await page.getByLabel('Active server').selectOption('srv-full-04');
		await page.getByRole('tab', { name: /Updates/i }).click();

		// 1. Nginx clean update (no new permissions) -> Atomic Update -> Rollback
		const nginxCard = page.locator('article', { hasText: 'Nginx & Auto-SSL' });
		await nginxCard.getByRole('button', { name: /Review & Update/i }).click();
		const nginxUpdateDialog = page.locator('dialog[open]');
		await expect(nginxUpdateDialog).toContainText('No new permissions requested');
		await expect(nginxUpdateDialog).toContainText('OS Package Isolation');
		await nginxUpdateDialog.getByRole('button', { name: /Run Atomic Update/i }).click();

		// Wait for atomic update to complete and verify Rollback banner appears
		await page.getByRole('tab', { name: /Installed/i }).click();
		const updatedNginxCard = page.locator('article', { hasText: 'Nginx & Auto-SSL' });
		await expect(updatedNginxCard).toContainText('v1.4.0', { timeout: 8000 });
		await expect(updatedNginxCard).toContainText('Previous release v1.3.0 kept');
		await updatedNginxCard.getByRole('button', { name: /Rollback/i }).click();
		const rollbackDialog = page.locator('dialog[open]');
		await expect(rollbackDialog).toContainText('Rollback Nginx & Auto-SSL?');
		await rollbackDialog.getByRole('button', { name: /Rollback to v1\.3\.0/i }).click();
		await expect(updatedNginxCard).toContainText('v1.3.0', { timeout: 6000 });

		// 2. Mail Server update with Permission Diff Guard (+port 4190, +/var/lib/rspamd)
		const mailCard = page.locator('article', { hasText: 'Mail Server Suite' });
		await mailCard.getByRole('button', { name: /Review & Update/i }).click();
		const mailUpdateDialog = page.locator('dialog[open]');
		await expect(mailUpdateDialog).toContainText('Permission Diff Detected');
		await expect(mailUpdateDialog).toContainText('4190');
		await expect(mailUpdateDialog).toContainText('/var/lib/rspamd');

		const approveBtn = mailUpdateDialog.getByRole('button', {
			name: /Approve Permissions & Update/i
		});
		await expect(approveBtn).toBeDisabled();
		await mailUpdateDialog.getByRole('checkbox').check();
		await expect(approveBtn).toBeEnabled();
		await approveBtn.click();

		await expect(mailCard).toContainText('v1.5.0', { timeout: 8000 });
		await expect(mailCard).toContainText('Previous release v1.4.2 kept');
	});

	test('security center live CIS/OWASP audit detects gaps and hardens with 1-click baseline', async ({
		page
	}) => {
		await page.goto('/security');
		await page.evaluate(() => localStorage.clear());
		await page.reload();

		// Switch to All-In-One Showcase node to audit host + all 8 active plugins
		await page.getByLabel('Active server').selectOption('srv-full-04');
		await expect(page.getByRole('heading', { name: /Security Center/i })).toBeVisible();

		// Verify initial unhardened critical SSH & 2FA gaps are flagged
		await expect(page.getByText('Disable SSH Password Authentication (Key-Only)')).toBeVisible();
		await expect(page.getByText('Enforce 2FA / Passkey for Panel Administrators')).toBeVisible();

		// Click 1-click fix for SSH Password Authentication
		await page.getByRole('button', { name: /Enforce SSH Keys Only/i }).click();
		await expect(page.getByRole('button', { name: /Enforce SSH Keys Only/i })).toHaveCount(0);

		// Apply Enterprise Security Baseline for all remaining auto-fixable findings
		await page.getByRole('button', { name: /Apply Enterprise Baseline/i }).click();
		await expect(page.getByRole('button', { name: /Baseline Applied/i })).toBeVisible();

		// Add a trusted VPN CIDR to Panel IP Allowlist
		await page.getByLabel('Panel allowed CIDR').fill('100.64.0.0/10');
		await page.getByRole('button', { name: /^Add$/i }).click();
		await expect(page.getByRole('button', { name: 'Remove 100.64.0.0/10' })).toBeVisible();

		// Docker Image Trivy CVE Audit flagged in Security Center -> jump to Docker Images -> inspect & patch
		await expect(
			page.getByText('Zero Critical CVEs or Leaked Secrets in Active Docker Images')
		).toBeVisible();
		await page.getByRole('link', { name: /Inspect Images & Patch/i }).click();
		await expect(page).toHaveURL(/\/plugins\/docker-engine\/images$/);

		const kumaRow = page.locator('tr', { hasText: 'louislam/uptime-kuma' });
		await expect(kumaRow).toContainText('1 Critical');
		await kumaRow.getByRole('button', { name: /Inspect Audit/i }).click();
		const cveDialog = page.locator('dialog[open]');
		await expect(cveDialog).toContainText('CVE-2025-31133');
		await expect(cveDialog).toContainText('USER root');
		await cveDialog.getByRole('button', { name: /Pull Patched Tag/i }).click();

		await expect(page.locator('tr', { hasText: 'louislam/uptime-kuma' })).toContainText(
			':1.23.16-alpine'
		);
		await expect(page.locator('tr', { hasText: 'louislam/uptime-kuma' })).toContainText('Clean');
	});

	test('enterprise core phase 1.5: Login Passkey, Ctrl+K Palette, Audit Logs, Alerts, Firewall Guard, Sessions/Tokens, chmod, OS CVEs & Cron Logs', async ({
		page
	}) => {
		const errors: string[] = [];
		page.on('pageerror', (err) => errors.push(`pageerror: ${err.message}`));
		page.on('console', (msg) => {
			if (msg.type() === 'error') errors.push(`console.error: ${msg.text()}`);
		});

		// 1. Zero-Trust Login Screen (/login) -> Passkey 1-click sign-in
		await page.goto('/login');
		await page.evaluate(() => localStorage.clear());
		await page.reload();
		await expect(page.getByRole('heading', { name: /Sign in to vPanel/i })).toBeVisible();
		await page.getByRole('button', { name: /Sign in with Passkey/i }).click();
		await expect(page).toHaveURL(/\/$/);
		await expect(page.getByText('Security Posture Score')).toBeVisible();

		// 2. Command Palette (Ctrl+K) -> jump to Global Audit Logs
		await page.keyboard.press('Control+k');
		const palette = page.locator('dialog[open]');
		await expect(palette).toBeVisible();
		await palette.getByLabel(/Search commands/i).fill('Global Audit');
		await palette.getByRole('button', { name: /Global Audit Logs/i }).click();
		await expect(page).toHaveURL(/\/audit$/);
		await expect(page.getByText('WebAuthn Passkey login verified')).toBeVisible();

		// 3. Alert Channels: Add WhatsApp (WAHA) & verify existing Telegram/WhatsApp
		await page.goto('/settings/notifications');
		await expect(page.getByText('WhatsApp On-Call (WAHA)')).toBeVisible();
		await page.getByRole('button', { name: /Add Channel/i }).click();
		const alertDialog = page.locator('dialog[open]');
		await alertDialog.getByPlaceholder('SRE Slack #alerts').fill('Ops WhatsApp');
		await alertDialog.getByPlaceholder('6281234567890').fill('6281122334455');
		await alertDialog.getByRole('button', { name: /Save Channel/i }).click();
		await expect(page.getByText('Ops WhatsApp', { exact: true })).toBeVisible();

		// 3b. Inbound Deploy Webhooks (GitHub Actions YAML + Test Deploy + Delivery History)
		await page.goto('/settings/webhooks');
		await page.getByRole('button', { name: /GitHub YAML/i }).first().click();
		await expect(page.locator('dialog[open]')).toContainText('X-Hub-Signature-256');
		await page.locator('dialog[open]').getByRole('button', { name: /^Close$/i }).click();
		await page.getByRole('button', { name: /Test Deploy/i }).first().click();
		await page.getByRole('button', { name: /Deliveries/i }).first().click();
		await expect(page.locator('dialog[open]')).toContainText('HTTP 200');
		await page.locator('dialog[open]').getByRole('button', { name: /^Close$/i }).click();

		// 4. Firewall Anti-Lockout Guard
		await page.goto('/firewall');
		await expect(page.locator('tr', { hasText: '22/tcp' })).toContainText('Anti-Lockout Protected');

		// 5. Users: Sessions Revoke & Scoped API Token Generation
		await page.goto('/users');
		await page.getByRole('tab', { name: /Sessions & API Tokens/i }).click();
		await page.getByRole('button', { name: /Create API Token/i }).click();
		const tokDialog = page.locator('dialog[open]');
		await tokDialog.getByPlaceholder('Terraform CI Runner').fill('Deploy Bot');
		await tokDialog.getByRole('button', { name: /Generate Token/i }).click();
		await expect(tokDialog).toContainText('Copy your API token now');
		await tokDialog.getByRole('button', { name: /^Done$/i }).click();
		await expect(page.getByText('Deploy Bot', { exact: true })).toBeVisible();

		// 6. File Manager: chmod / chown modal + SFTP Chroot Account creation
		await page.goto('/files');
		await page.getByRole('button', { name: 'Permissions config.toml' }).click();
		const chmodDialog = page.locator('dialog[open]');
		await chmodDialog.getByRole('button', { name: /0600/i }).click();
		await chmodDialog.getByRole('button', { name: /Apply chmod/i }).click();
		await expect(page.locator('tr', { hasText: 'config.toml' })).toContainText('-rw-------');

		await page.getByRole('tab', { name: /SFTP \/ FTPS Accounts/i }).click();
		await page.getByRole('button', { name: /Add SFTP \/ FTPS Account/i }).click();
		const ftpDialog = page.locator('dialog[open]');
		await ftpDialog.getByPlaceholder('sftp_freelancer').fill('sftp_e2e');
		await ftpDialog.getByRole('button', { name: /Create Account/i }).click();
		await expect(page.getByText('sftp_e2e', { exact: true })).toBeVisible();

		// 7. Services: OS Security CVE Updates (isolated from .vpkg)
		await page.goto('/services');
		await page.getByRole('tab', { name: /OS Security Updates/i }).click();
		await page.getByRole('button', { name: /Apply Security CVEs Only/i }).click();
		await expect(page.getByRole('button', { name: /Apply Security CVEs Only \(0\)/i })).toBeDisabled();

		// 8. Cron Jobs: Execution Output Modal
		await page.goto('/cron');
		await page.getByRole('button', { name: /Output SSL Certificate/i }).click();
		await expect(page.locator('dialog[open]')).toContainText('Exit code: 0');

		expect(errors).toEqual([]);
	});

	test('cPanel/CyberPanel hosting ecosystem plugins: MariaDB, PHP/WordPress, Multi-Tenant WHM & Webmail SSO', async ({
		page
	}) => {
		const errors: string[] = [];
		page.on('pageerror', (err) => errors.push(`pageerror: ${err.message}`));
		page.on('console', (msg) => {
			if (msg.type() === 'error') errors.push(`console.error: ${msg.text()}`);
		});

		await page.goto('/');
		await page.evaluate(() => localStorage.clear());
		await page.reload();

		await page.getByLabel('Active server').selectOption('srv-full-04');
		await expect(page.locator('aside')).toContainText('Active Plugins (13)');

		// 1. MariaDB / MySQL Studio + Adminer SSO
		await page.goto('/plugins/mariadb-db');
		await page.getByRole('button', { name: /Create Database/i }).click();
		const mdbDialog = page.locator('dialog[open]');
		await mdbDialog.getByPlaceholder('wp_store_prod').fill('wp_shop_e2e');
		await mdbDialog.getByRole('button', { name: /Create Database/i }).click();
		await expect(page.getByText('wp_shop_e2e', { exact: true })).toBeVisible();
		await page.getByRole('button', { name: /Web DB Explorer/i }).first().click();
		await expect(page.locator('dialog[open]')).toContainText('Zero-Exposure Ephemeral DB Explorer');
		await page.locator('dialog[open]').getByRole('button', { name: /Launch Adminer SSO/i }).click();
		await expect(page.getByText('MariaDB / MySQL Table Browser & SQL Runner')).toBeVisible();
		await page.getByRole('tab', { name: /SQL Runner/i }).click();
		await page.getByRole('button', { name: /Run Query/i }).click();
		await expect(page.getByText(/Returned \d+ row\(s\)/i)).toBeVisible();

		// 1b. PostgreSQL Table Browser & SQL Runner
		await page.goto('/plugins/postgres-db/browser');
		await expect(page.getByText('PostgreSQL Table Browser & SQL Runner')).toBeVisible();
		await page.getByRole('tab', { name: /Schema & Indexes/i }).click();
		await expect(page.getByText(/Columns —/i)).toBeVisible();

		// 2. PHP & WordPress Toolkit: 1-Click Install + Staging + PHP-FPM Runtimes
		await page.goto('/plugins/php-wordpress');
		await page.getByRole('button', { name: /Install WordPress/i }).click();
		const wpDialog = page.locator('dialog[open]');
		await wpDialog.getByPlaceholder('shop.mybrand.id').fill('wp-e2e.id');
		await wpDialog.getByRole('button', { name: /Install Site/i }).click();
		await expect(page.getByText('wp-e2e.id', { exact: true })).toBeVisible();
		await page
			.getByRole('navigation', { name: 'PHP and WordPress navigation' })
			.getByRole('link', { name: /PHP-FPM Runtimes/i })
			.click();
		await expect(page.getByText('Multi-Version PHP-FPM Runtimes')).toBeVisible();

		// 3. Multi-Tenant Hosting Accounts & Packages (WHM) full drill-down + Packages + Billing API
		await page.goto('/plugins/hosting-tenants');
		await page.getByRole('button', { name: /Create Hosting Account/i }).click();
		const whmDialog = page.locator('dialog[open]');
		await whmDialog.getByPlaceholder('client_studio').fill('e2e_client');
		await whmDialog.getByLabel('Primary Domain').fill('e2eclient.id');
		await whmDialog.getByRole('button', { name: /Provision Account/i }).click();
		await expect(page).toHaveURL(/\/plugins\/hosting-tenants\/accounts\/e2e_client$/);
		await page.getByRole('button', { name: /Create Migration Archive/i }).click();
		await expect(page.getByRole('main').getByText(/cpmove-e2e_client/)).toBeVisible();

		// Smart Reset Password modal uses fallback link when SMTP disabled
		await page.getByRole('button', { name: /Reset Password/i }).click();
		const resetDialog = page.locator('dialog[open]');
		await expect(resetDialog).toContainText('Manual Link Fallback');
		await resetDialog.getByRole('button', { name: /Generate One-Time Reset Link/i }).click();
		await expect(resetDialog).toContainText('One-Time Password Reset Link');
		await resetDialog.getByRole('button', { name: /^Close$/i }).click();

		await page.getByRole('tab', { name: /Domains/i }).click();
		await page.getByLabel('New addon domain').fill('shop.e2eclient.id');
		await page.getByRole('button', { name: /Add Addon Domain/i }).click();
		await expect(page.getByText('shop.e2eclient.id', { exact: true })).toBeVisible();

		const whmNav = page.getByRole('navigation', { name: 'Hosting Accounts navigation' });
		await whmNav.getByRole('link', { name: /Hosting Packages/i }).click();
		await page.getByRole('button', { name: /Edit & Features/i }).first().click();
		await expect(page.locator('dialog[open]')).toContainText('Package Feature List');
		await page.locator('dialog[open]').getByRole('button', { name: /Save Package Changes/i }).click();

		await whmNav.getByRole('link', { name: /WHMCS \/ Billing API/i }).click();
		await expect(page.getByText('WHMCS / FOSSBilling / Blesta Provisioning API')).toBeVisible();
		await page.getByRole('button', { name: /Rotate API Key/i }).click();
		await page.locator('dialog[open]').getByRole('button', { name: /Rotate API Key/i }).click();
		await expect(page.getByText(/New API Key/i)).toBeVisible();
		await page.getByRole('button', { name: /Test CreateAccount/i }).click();
		await expect(page.getByText(/WHMCS Invoice #4902 Paid/)).toBeVisible();

		expect(errors).toEqual([]);
	});

	test('Zero-Trust Webmail, Fleet mTLS Join, Self-Updates & Customer Portal isolation', async ({
		page
	}) => {
		const errors: string[] = [];
		page.on('pageerror', (err) => errors.push(`pageerror: ${err.message}`));
		page.on('console', (msg) => {
			if (msg.type() === 'error') errors.push(`console.error: ${msg.text()}`);
		});

		await page.goto('/');
		await page.evaluate(() => localStorage.clear());
		await page.reload();
		await page.getByLabel('Active server').selectOption('srv-full-04');
		await expect(page.locator('aside')).toContainText('Active Plugins (13)');

		// 4. Zero-Trust Standalone Encrypted Webmail (/webmail — isolated from Admin sidebar!)
		await page.goto('/plugins/mail-suite/webmail');
		await expect(page.getByText('Zero-Trust Mailbox Privacy Lock Active')).toBeVisible();
		await page.goto('/plugins/mail-suite/domains/vpanel.dev');
		await page.getByRole('link', { name: /^Webmail$/i }).first().click();
		await expect(page).toHaveURL(/\/webmail\?email=/);
		await expect(page.locator('aside')).toHaveCount(0);
		await page.getByLabel(/Mailbox Password/i).fill('mailbox-secret-2026');
		await page.getByRole('button', { name: /Sign In & Unlock Inbox/i }).click();
		await expect(page.getByText('Welcome to vPanel Built-in Webmail (DKIM Ready)')).toBeVisible();
		await page.getByText('Welcome to vPanel Built-in Webmail (DKIM Ready)').click();
		await expect(page.getByText(/DKIM Signed/i)).toBeVisible();
		await page.getByRole('button', { name: /^Headers$/i }).click();
		await expect(page.getByText(/DKIM-Signature: v=1; a=rsa-sha256/)).toBeVisible();
		await page.getByRole('button', { name: /^Compose$/i }).click();
		const composeDialog = page.locator('dialog[open]');
		await composeDialog.getByLabel(/^To$/i).fill('admin@vpanel.dev');
		await composeDialog.getByLabel(/^Subject$/i).fill('E2E Built-in Webmail Test');
		await composeDialog.getByLabel(/^Message$/i).fill('Testing real built-in Webmail compose flow.');
		await composeDialog.getByRole('button', { name: /Send Email/i }).click();
		await expect(page.getByRole('status').first()).toContainText(/Email sent/i);
		await page.getByRole('button', { name: /Security & Filters/i }).click();
		await expect(page.locator('dialog[open]')).toContainText('EC P-256 private key');
		await page.locator('dialog[open]').getByRole('button', { name: /^Done$/i }).click();

		// Return to Admin dashboard before step 5 Admin Sign Out test
		await page.goto('/servers');
		await expect(page.getByText('Internal Fleet mTLS Certificate Authority')).toBeVisible();
		await page.getByRole('button', { name: /1-Click Join \(mTLS\)/i }).click();
		await page.locator('dialog[open]').getByRole('button', { name: /Generate 1-Line Join Command/i }).click();
		await expect(page.locator('dialog[open]')).toContainText('--join-token');
		await page.locator('dialog[open]').getByRole('button', { name: /^Close$/i }).click();

		await page.goto('/settings/updates');
		await expect(page.getByText('Panel Self-Update Engine')).toBeVisible();
		await page.getByRole('button', { name: /Check for Updates/i }).click();

		await page.goto('/');

		// 5. Admin Username Menu -> Sign Out Confirmation Modal -> /login -> Customer Hosting Login -> Isolated Portal -> Customer Menu Sign Out Confirmation
		await page.getByRole('button', { name: /Account menu \(supardi\)/i }).click();
		await page.getByRole('menuitem', { name: /Sign Out/i }).click();
		const adminLogoutDialog = page.locator('dialog[open]');
		await expect(adminLogoutDialog).toContainText('Confirm Sign Out');
		await adminLogoutDialog.getByRole('button', { name: /^Sign Out$/i }).click();
		await expect(page).toHaveURL(/\/login$/);
		await expect(page.getByRole('heading', { name: /Sign in to vPanel/i })).toBeVisible();

		await page.getByRole('link', { name: /Customer Portal/i }).click();
		await expect(page).toHaveURL(/\/portal\/login$/);
		await expect(page.getByRole('heading', { name: /Customer Portal/i })).toBeVisible();
		await page.getByLabel(/Username, Domain, or Email/i).fill('tokobagus');
		await page.getByLabel(/^Password$/i).fill('customer-secret');
		await page.getByRole('button', { name: /Sign In/i }).click();
		await expect(page).toHaveURL(/\/portal\?tenant=tokobagus$/);
		await expect(page.locator('aside')).toHaveCount(0);
		await expect(page.getByText('Hosting Portal', { exact: true })).toBeVisible();
		await page.getByRole('button', { name: /Open Table Browser & SQL/i }).click();
		await expect(page.getByText('MariaDB (Tenant Scoped) Table Browser & SQL Runner')).toBeVisible();

		await page.getByRole('button', { name: /Customer account menu \(tokobagus\)/i }).click();
		await page.getByRole('menuitem', { name: /Sign Out/i }).click();
		const portalLogoutDialog = page.locator('dialog[open]');
		await expect(portalLogoutDialog).toContainText('Confirm Sign Out');
		await portalLogoutDialog.getByRole('button', { name: /^Sign Out$/i }).click();
		await expect(page).toHaveURL(/\/portal\/login$/);

		expect(errors).toEqual([]);
	});
});
