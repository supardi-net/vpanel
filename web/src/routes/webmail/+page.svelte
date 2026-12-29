<script lang="ts">
	import { untrack } from 'svelte';
	import { page } from '$app/state';
	import {
		changeLiveWebmailPassword,
		createLiveWebmailSieveRule,
		deleteLiveWebmailMessage,
		deleteLiveWebmailSieveRule,
		disableLiveWebmailTotp,
		emptyLiveWebmailFolder,
		fetchLiveWebmailMe,
		fetchLiveWebmailMessage,
		fetchLiveWebmailMessages,
		fetchLiveWebmailSieve,
		loginLiveWebmail,
		logoutLiveWebmail,
		markAllLiveWebmailRead,
		markLiveWebmailRead,
		recoverLiveWebmailWithKey,
		resolveLiveApiBase,
		saveLiveWebmailAutoResponder,
		saveLiveWebmailDraft,
		sendLiveWebmailMessage,
		setupLiveWebmailTotp,
		verifyLiveWebmailTotp,
		webmailAttachmentDownloadUrl,
		type LiveMailSieveRule,
		type WebmailFolder,
		type WebmailFolderCounts,
		type WebmailMessageDetail,
		type WebmailMessageSummary
	} from '#lib/api/client';
	import Badge from '#lib/components/ui/Badge.svelte';
	import Modal from '#lib/components/ui/Modal.svelte';
	import { confirmStore } from '#lib/stores/confirm.svelte';
	import { themeStore } from '#lib/stores/theme.svelte';
	import { toastStore } from '#lib/stores/toast.svelte';
	import {
		AlertTriangle,
		CheckCheck,
		Code2,
		Copy,
		Download,
		FileEdit,
		Filter,
		Inbox,
		KeyRound,
		Lock,
		LogOut,
		Mail,
		MailOpen,
		Moon,
		Paperclip,
		PenSquare,
		Plus,
		RefreshCw,
		Reply,
		Save,
		Search,
		Send,
		Settings,
		ShieldCheck,
		Smartphone,
		Sun,
		Trash2,
		X
	} from '@lucide/svelte';

	const SAFE_HTML_ELEMENTS = [
		'p',
		'br',
		'b',
		'strong',
		'i',
		'em',
		'u',
		'blockquote',
		'ul',
		'ol',
		'li',
		'pre',
		'code',
		'h1',
		'h2',
		'h3',
		'h4',
		'hr',
		'a',
		'span',
		'div',
		'table',
		'thead',
		'tbody',
		'tr',
		'th',
		'td'
	];
	const SAFE_HTML_ATTRS = ['href', 'title'];

	function renderSafeHtml(container: HTMLElement, rawHtml: string) {
		const elWithSanitizer = container as HTMLElement & {
			setHTML?: (input: string, opts?: { sanitizer?: { elements: string[]; attributes: string[] } }) => void;
		};
		if (typeof elWithSanitizer.setHTML === 'function') {
			elWithSanitizer.setHTML(rawHtml, {
				sanitizer: { elements: SAFE_HTML_ELEMENTS, attributes: SAFE_HTML_ATTRS }
			});
			return;
		}
		const doc = new DOMParser().parseFromString(rawHtml, 'text/html');
		const allowed = new Set(SAFE_HTML_ELEMENTS);
		const cloneSafeNode = (node: Node): Node | null => {
			if (node.nodeType === Node.TEXT_NODE) {
				return document.createTextNode(node.textContent ?? '');
			}
			if (node.nodeType !== Node.ELEMENT_NODE) return null;
			const srcEl = node as HTMLElement;
			const tag = srcEl.tagName.toLowerCase();
			if (!allowed.has(tag)) {
				if (tag === 'script' || tag === 'style' || tag === 'iframe' || tag === 'object') {
					return null;
				}
				const frag = document.createDocumentFragment();
				for (const child of Array.from(srcEl.childNodes)) {
					const safeChild = cloneSafeNode(child);
					if (safeChild) frag.appendChild(safeChild);
				}
				return frag;
			}
			const cleanEl = document.createElement(tag);
			if (tag === 'a') {
				const href = srcEl.getAttribute('href')?.trim() ?? '';
				if (/^(https?:|mailto:)/i.test(href)) {
					cleanEl.setAttribute('href', href);
					cleanEl.setAttribute('rel', 'noopener noreferrer nofollow');
					cleanEl.setAttribute('target', '_blank');
				}
			}
			for (const child of Array.from(srcEl.childNodes)) {
				const safeChild = cloneSafeNode(child);
				if (safeChild) cleanEl.appendChild(safeChild);
			}
			return cleanEl;
		};
		const frag = document.createDocumentFragment();
		for (const child of Array.from(doc.body.childNodes)) {
			const safeChild = cloneSafeNode(child);
			if (safeChild) frag.appendChild(safeChild);
		}
		container.replaceChildren(frag);
	}

	// Standalone live/mock detection & zero-trust mailbox session
	let apiBase = $state<string | null>(null);
	let liveMode = $state(false);
	let checkingSession = $state(true);
	let authenticated = $state(false);
	let signedInMailbox = $state('');
	let mailboxEncrypted = $state(true);
	let mailboxTotpEnabled = $state(false);
	let quotaGb = $state(5);
	let usedMb = $state(0);

	// Auth form state
	let authTab = $state<'login' | 'recover'>('login');
	let loginEmail = $state('');
	let loginPassword = $state('');
	let loginTotpCode = $state('');
	let loginTotpRequired = $state(false);
	let loginError = $state('');
	let loggingIn = $state(false);

	// Per-mailbox 2FA TOTP self-service state
	let totpSetupSecret = $state<string | null>(null);
	let totpSetupUri = $state<string | null>(null);
	let totpVerifyCode = $state('');
	let totpDisablePw = $state('');
	let totpDisableCode = $state('');
	let totpBusy = $state(false);
	let savingDraft = $state(false);

	// Recovery form state
	let recoverEmail = $state('');
	let recoverKey = $state('');
	let recoverNewPassword = $state('');
	let recoverError = $state('');
	let recovering = $state(false);
	let recoveredNewKey = $state<string | null>(null);

	// Mailbox reader state
	let activeFolder = $state<WebmailFolder>('inbox');
	let searchQuery = $state('');
	let loadingList = $state(false);
	let loadingMessage = $state(false);
	let sending = $state(false);
	let counts = $state<WebmailFolderCounts>({
		inbox: 0,
		inboxUnread: 0,
		sent: 0,
		drafts: 0,
		junk: 0,
		trash: 0
	});
	let messages = $state<WebmailMessageSummary[]>([]);
	let selectedId = $state<string | null>(null);
	let activeDetail = $state<WebmailMessageDetail | null>(null);
	let showRawHeaders = $state(false);
	let renderHtmlMode = $state(false);
	let htmlContainer = $state<HTMLDivElement | null>(null);

	// Compose Modal
	let composeOpen = $state(false);
	let composeTo = $state('');
	let composeCc = $state('');
	let composeSubject = $state('');
	let composeBody = $state('');
	let composeInReplyTo = $state<string | undefined>(undefined);
	let composeAttachments = $state<
		{ filename: string; contentType: string; sizeBytes: number; dataBase64: string }[]
	>([]);
	let composeError = $state('');
	let toTouched = $state(false);
	let subjectTouched = $state(false);

	// Self-Service Security & Filters Modal
	let settingsOpen = $state(false);
	let settingsTab = $state<'security' | 'filters'>('security');
	let currentPw = $state('');
	let nextPw = $state('');
	let changingPw = $state(false);
	let rotatedRecoveryKey = $state<string | null>(null);
	let pwError = $state('');

	let loadingSieve = $state(false);
	let oooEnabled = $state(false);
	let oooSubject = $state('Out of Office');
	let oooBody = $state(
		'Thank you for your email. I am currently away and will respond upon my return.'
	);
	let oooStart = $state('');
	let oooEnd = $state('');
	let savingOoo = $state(false);
	let sieveRules = $state<LiveMailSieveRule[]>([]);
	let newRuleName = $state('');
	let newRuleField = $state<LiveMailSieveRule['matchField']>('subject');
	let newRuleValue = $state('');
	let newRuleAction = $state<LiveMailSieveRule['action']>('move');
	let newRuleTarget = $state('Archive');

	// Sign-out confirmation modal
	let logoutConfirmOpen = $state(false);

	// Offline/mock messages store (so Playwright E2E and mock previews work seamlessly)
	let mockMessages = $state<Record<string, WebmailMessageDetail[]>>({});

	function ensureMockSeed(mailbox: string): WebmailMessageDetail[] {
		if (!mockMessages[mailbox]) {
			const domain = mailbox.split('@')[1] ?? 'vpanel.dev';
			const now = Math.floor(Date.now() / 1000);
			const sig = `v=1; a=rsa-sha256; c=relaxed/relaxed; d=${domain}; s=vpanel2026; h=Date:From:To:Subject:Message-ID; bh=demoHash==; b=demoSignature==`;
			mockMessages[mailbox] = [
				{
					id: 'mock-welcome-1',
					folder: 'inbox',
					from: `postmaster@${domain}`,
					to: mailbox,
					cc: '',
					subject: 'Welcome to vPanel Built-in Webmail (DKIM Ready)',
					date: '2026-12-29 13:20 UTC',
					timestamp: now - 120,
					messageId: `<welcome.${now}@${domain}>`,
					textBody: `Hello,\n\nYour Zero-Access encrypted mailbox ${mailbox} is active on Postfix + Dovecot (mail_crypt EC P-256) with OpenDKIM RSA-2048 signing.\n\nMessages are stored as ciphertext on disk and can only be unlocked with your personal mailbox password or Recovery Key.\n\n— vPanel Mail Server`,
					htmlBody: null,
					unread: true,
					hasDkim: true,
					dkimSignature: sig,
					dkimDomain: domain,
					dkimSelector: 'vpanel2026',
					headers: [
						{ name: 'From', value: `postmaster@${domain}` },
						{ name: 'To', value: mailbox },
						{ name: 'Subject', value: 'Welcome to vPanel Built-in Webmail (DKIM Ready)' },
						{ name: 'DKIM-Signature', value: sig },
						{ name: 'X-vPanel-Storage', value: 'Dovecot mail_crypt (prime256v1 Zero-Access)' }
					],
					rawHeaders: `From: postmaster@${domain}\nTo: ${mailbox}\nSubject: Welcome to vPanel Built-in Webmail (DKIM Ready)\nDKIM-Signature: ${sig}\nX-vPanel-Storage: Dovecot mail_crypt (prime256v1 Zero-Access)`,
					attachments: [],
					sizeBytes: 640
				}
			];
		}
		return mockMessages[mailbox];
	}

	function computeMockCounts(mailbox: string): WebmailFolderCounts {
		const list = ensureMockSeed(mailbox);
		const inboxList = list.filter((m) => m.folder === 'inbox');
		return {
			inbox: inboxList.length,
			inboxUnread: inboxList.filter((m) => m.unread).length,
			sent: list.filter((m) => m.folder === 'sent').length,
			drafts: list.filter((m) => m.folder === 'drafts').length,
			junk: list.filter((m) => m.folder === 'junk').length,
			trash: list.filter((m) => m.folder === 'trash').length
		};
	}

	let booted = false;
	$effect(() => {
		if (booted) return;
		booted = true;
		const prefill = page.url.searchParams.get('email') ?? page.url.searchParams.get('mailbox') ?? '';
		if (prefill) {
			loginEmail = prefill;
			recoverEmail = prefill;
		}
		const base = resolveLiveApiBase();
		if (base === null) {
			checkingSession = false;
			return;
		}
		void (async () => {
			const me = await fetchLiveWebmailMe(base);
			if (me) {
				apiBase = base;
				liveMode = true;
				if (me.authenticated && me.mailbox) {
					authenticated = true;
					signedInMailbox = me.mailbox;
					mailboxEncrypted = me.encrypted !== false;
					mailboxTotpEnabled = me.totpEnabled === true;
					quotaGb = me.quotaGb ?? 5;
					usedMb = me.usedMb ?? 0;
				}
			}
			checkingSession = false;
		})();
	});

	async function loadMessages(folder: WebmailFolder, query: string) {
		if (!authenticated || !signedInMailbox) return;
		if (liveMode && apiBase !== null) {
			loadingList = true;
			const res = await fetchLiveWebmailMessages(apiBase, folder, query);
			loadingList = false;
			if (res.unauthorized) {
				authenticated = false;
				signedInMailbox = '';
				toastStore.push('Webmail session expired — please sign in again.', { tone: 'warn' });
				return;
			}
			if (res.ok) {
				counts = res.counts ?? counts;
				messages = res.messages ?? [];
				if (selectedId && !messages.some((m) => m.id === selectedId)) {
					selectedId = null;
					activeDetail = null;
				}
			} else if (res.message) {
				toastStore.push('Failed loading mailbox', { description: res.message, tone: 'danger' });
			}
			return;
		}

		// Mock mode
		const all = ensureMockSeed(signedInMailbox);
		counts = computeMockCounts(signedInMailbox);
		const q = query.trim().toLowerCase();
		messages = all
			.filter((m) => m.folder === folder)
			.filter(
				(m) =>
					!q ||
					m.subject.toLowerCase().includes(q) ||
					m.from.toLowerCase().includes(q) ||
					m.to.toLowerCase().includes(q) ||
					m.textBody.toLowerCase().includes(q)
			)
			.sort((a, b) => b.timestamp - a.timestamp)
			.map((m) => ({
				id: m.id,
				folder: m.folder,
				from: m.from,
				to: m.to,
				cc: m.cc,
				subject: m.subject,
				date: m.date,
				timestamp: m.timestamp,
				snippet: m.textBody.replace(/\s+/g, ' ').slice(0, 140),
				unread: m.unread,
				hasDkim: m.hasDkim,
				dkimDomain: m.dkimDomain,
				dkimSelector: m.dkimSelector,
				attachmentCount: m.attachments?.length ?? 0,
				sizeBytes: m.sizeBytes
			}));
	}

	$effect(() => {
		if (!authenticated || !signedInMailbox) return;
		const folder = activeFolder;
		const q = searchQuery;
		untrack(() => {
			void loadMessages(folder, q);
		});
	});

	$effect(() => {
		if (renderHtmlMode && htmlContainer && activeDetail?.htmlBody) {
			renderSafeHtml(htmlContainer, activeDetail.htmlBody);
		}
	});

	async function handleLogin(e: SubmitEvent) {
		e.preventDefault();
		loginError = '';
		const email = loginEmail.trim().toLowerCase();
		if (!email.includes('@') || !loginPassword) {
			loginError = 'Enter a valid mailbox email address and password.';
			return;
		}

		if (liveMode && apiBase !== null) {
			loggingIn = true;
			const res = await loginLiveWebmail(apiBase, {
				email,
				password: loginPassword,
				totpCode: loginTotpRequired ? loginTotpCode.trim() : undefined
			});
			loggingIn = false;
			if (res.totpRequired && !res.ok) {
				loginTotpRequired = true;
				loginError = res.message;
				return;
			}
			if (!res.ok || !res.mailbox) {
				loginError = res.message;
				return;
			}
			authenticated = true;
			signedInMailbox = res.mailbox;
			mailboxEncrypted = res.encrypted !== false;
			mailboxTotpEnabled = res.totpEnabled === true;
			loginPassword = '';
			loginTotpCode = '';
			loginTotpRequired = false;
			toastStore.push(`Signed in to ${res.mailbox}`, {
				description: 'Zero-Access encrypted mailbox unlocked in RAM.',
				tone: 'ok'
			});
			await loadMessages('inbox', '');
			return;
		}

		// Mock mode sign-in
		if (loginPassword.length < 4) {
			loginError = 'Password must be at least 4 characters.';
			return;
		}
		authenticated = true;
		signedInMailbox = email;
		mailboxEncrypted = true;
		loginPassword = '';
		toastStore.push(`Signed in to ${email}`, { tone: 'ok' });
		await loadMessages('inbox', '');
	}

	async function handleRecoverVault(e: SubmitEvent) {
		e.preventDefault();
		recoverError = '';
		recoveredNewKey = null;
		const email = recoverEmail.trim().toLowerCase();
		if (!email.includes('@') || !recoverKey.trim() || recoverNewPassword.trim().length < 8) {
			recoverError = 'Provide email, Recovery Key (VPMAIL-...), and a new password (8+ chars).';
			return;
		}

		if (liveMode && apiBase !== null) {
			recovering = true;
			const res = await recoverLiveWebmailWithKey(apiBase, {
				email,
				recoveryKey: recoverKey.trim(),
				newPassword: recoverNewPassword.trim()
			});
			recovering = false;
			if (!res.ok) {
				recoverError = res.message;
				return;
			}
			recoveredNewKey = res.recoveryKey ?? null;
			loginEmail = email;
			recoverKey = '';
			recoverNewPassword = '';
			toastStore.push('Mailbox unlocked & password rotated', {
				description: 'Save your newly rotated Recovery Key below.',
				tone: 'ok'
			});
			return;
		}

		// Mock mode recovery
		recoveredNewKey = 'VPMAIL-REC9-DEMO-7741-NEW2';
		loginEmail = email;
		recoverKey = '';
		recoverNewPassword = '';
		toastStore.push('Mailbox recovered (demo)', { tone: 'ok' });
	}

	async function confirmLogout() {
		logoutConfirmOpen = false;
		if (liveMode && apiBase !== null) {
			await logoutLiveWebmail(apiBase);
		}
		authenticated = false;
		signedInMailbox = '';
		messages = [];
		selectedId = null;
		activeDetail = null;
		toastStore.push('Signed out of Webmail (session key wiped)', { tone: 'info' });
	}

	async function openMessage(msg: WebmailMessageSummary) {
		selectedId = msg.id;
		showRawHeaders = false;
		renderHtmlMode = false;
		if (liveMode && apiBase !== null) {
			loadingMessage = true;
			const res = await fetchLiveWebmailMessage(apiBase, msg.id, activeFolder);
			loadingMessage = false;
			if (res.unauthorized) {
				authenticated = false;
				return;
			}
			if (res.ok && res.message) {
				activeDetail = res.message;
				if (res.counts) counts = res.counts;
				messages = messages.map((m) => (m.id === msg.id ? { ...m, unread: false } : m));
			} else {
				toastStore.push('Could not open email', { description: res.error, tone: 'danger' });
			}
			return;
		}

		const list = ensureMockSeed(signedInMailbox);
		const found = list.find((m) => m.id === msg.id);
		if (found) {
			found.unread = false;
			activeDetail = { ...found };
			counts = computeMockCounts(signedInMailbox);
			messages = messages.map((m) => (m.id === msg.id ? { ...m, unread: false } : m));
		}
	}

	async function toggleUnread(detail: WebmailMessageDetail) {
		const nextUnread = !detail.unread;
		if (liveMode && apiBase !== null) {
			const res = await markLiveWebmailRead(apiBase, detail.id, activeFolder, nextUnread);
			if (res.ok) {
				if (res.counts) counts = res.counts;
				activeDetail = { ...detail, unread: nextUnread };
				messages = messages.map((m) => (m.id === detail.id ? { ...m, unread: nextUnread } : m));
			}
			return;
		}
		const found = ensureMockSeed(signedInMailbox).find((m) => m.id === detail.id);
		if (found) {
			found.unread = nextUnread;
			activeDetail = { ...found };
			counts = computeMockCounts(signedInMailbox);
			messages = messages.map((m) => (m.id === detail.id ? { ...m, unread: nextUnread } : m));
		}
	}

	async function deleteMessage(detail: WebmailMessageDetail) {
		const permanent = activeFolder === 'trash';
		if (permanent) {
			const ok = await confirmStore.ask({
				title: 'Delete Email Permanently?',
				description: 'This permanently erases the encrypted email from your mailbox.',
				target: detail.subject,
				confirmLabel: 'Delete Permanently'
			});
			if (!ok) return;
		}

		if (liveMode && apiBase !== null) {
			const res = await deleteLiveWebmailMessage(apiBase, detail.id, activeFolder);
			if (res.ok) {
				toastStore.push(res.message, { tone: 'info' });
				if (res.counts) counts = res.counts;
				selectedId = null;
				activeDetail = null;
				await loadMessages(activeFolder, searchQuery);
			} else {
				toastStore.push('Delete failed', { description: res.message, tone: 'danger' });
			}
			return;
		}

		const list = ensureMockSeed(signedInMailbox);
		if (permanent) {
			mockMessages[signedInMailbox] = list.filter((m) => m.id !== detail.id);
		} else {
			const found = list.find((m) => m.id === detail.id);
			if (found) found.folder = 'trash';
		}
		selectedId = null;
		activeDetail = null;
		toastStore.push(permanent ? 'Email permanently deleted' : 'Moved to Trash', { tone: 'info' });
		await loadMessages(activeFolder, searchQuery);
	}

	function handleAttachmentFiles(e: Event) {
		const input = e.currentTarget as HTMLInputElement;
		const files = Array.from(input.files ?? []);
		for (const file of files) {
			if (composeAttachments.length >= 5) {
				toastStore.push('Maximum 5 attachments per email', { tone: 'warn' });
				break;
			}
			if (file.size > 5 * 1024 * 1024) {
				toastStore.push(`${file.name} exceeds 5 MB limit`, { tone: 'warn' });
				continue;
			}
			const reader = new FileReader();
			reader.onload = () => {
				const dataUrl = String(reader.result ?? '');
				const base64 = dataUrl.includes(',') ? dataUrl.split(',')[1] : dataUrl;
				composeAttachments = [
					...composeAttachments,
					{
						filename: file.name,
						contentType: file.type || 'application/octet-stream',
						sizeBytes: file.size,
						dataBase64: base64
					}
				];
			};
			reader.readAsDataURL(file);
		}
		input.value = '';
	}

	function openCompose(replyTo?: WebmailMessageDetail) {
		composeError = '';
		toTouched = false;
		subjectTouched = false;
		composeAttachments = [];
		if (replyTo) {
			composeTo = replyTo.from;
			composeCc = '';
			composeSubject = replyTo.subject.toLowerCase().startsWith('re:')
				? replyTo.subject
				: `Re: ${replyTo.subject}`;
			composeInReplyTo = replyTo.messageId || undefined;
			const quoted = replyTo.textBody
				.split('\n')
				.map((line) => `> ${line}`)
				.join('\n');
			composeBody = `\n\n--- On ${replyTo.date}, ${replyTo.from} wrote ---\n${quoted}`;
		} else {
			composeTo = '';
			composeCc = '';
			composeSubject = '';
			composeBody = '';
			composeInReplyTo = undefined;
		}
		composeOpen = true;
	}

	async function handleSendEmail(e: SubmitEvent) {
		e.preventDefault();
		toTouched = true;
		subjectTouched = true;
		composeError = '';
		if (!composeTo.trim() || !composeTo.includes('@')) {
			composeError = 'Please enter a valid recipient email address.';
			return;
		}
		if (!composeSubject.trim()) {
			composeError = 'Subject is required.';
			return;
		}

		if (liveMode && apiBase !== null) {
			sending = true;
			const res = await sendLiveWebmailMessage(apiBase, {
				to: composeTo.trim(),
				cc: composeCc.trim() || undefined,
				subject: composeSubject.trim(),
				body: composeBody,
				inReplyTo: composeInReplyTo,
				attachments: composeAttachments.map((a) => ({
					filename: a.filename,
					contentType: a.contentType,
					dataBase64: a.dataBase64
				}))
			});
			sending = false;
			if (res.unauthorized) {
				authenticated = false;
				composeOpen = false;
				return;
			}
			if (!res.ok) {
				composeError = res.message;
				return;
			}
			if (res.counts) counts = res.counts;
			composeOpen = false;
			toastStore.push('Email sent', { description: res.message, tone: 'ok' });
			await loadMessages(activeFolder, searchQuery);
			return;
		}

		// Mock mode send
		const now = Math.floor(Date.now() / 1000);
		const domain = signedInMailbox.split('@')[1] ?? 'vpanel.dev';
		const msgId = `mock-sent-${Date.now()}`;
		const sentMsg: WebmailMessageDetail = {
			id: msgId,
			folder: 'sent',
			from: signedInMailbox,
			to: composeTo.trim(),
			cc: composeCc.trim(),
			subject: composeSubject.trim(),
			date: 'Just now',
			timestamp: now,
			messageId: `<${msgId}@${domain}>`,
			textBody: composeBody,
			htmlBody: null,
			unread: false,
			hasDkim: true,
			dkimDomain: domain,
			dkimSelector: 'vpanel2026',
			headers: [
				{ name: 'From', value: signedInMailbox },
				{ name: 'To', value: composeTo.trim() },
				{ name: 'Subject', value: composeSubject.trim() }
			],
			rawHeaders: `From: ${signedInMailbox}\nTo: ${composeTo.trim()}\nSubject: ${composeSubject.trim()}`,
			attachments: composeAttachments.map((a, idx) => ({
				index: idx,
				filename: a.filename,
				contentType: a.contentType,
				sizeBytes: a.sizeBytes
			})),
			sizeBytes: composeBody.length + 220
		};
		mockMessages[signedInMailbox] = [sentMsg, ...ensureMockSeed(signedInMailbox)];
		composeOpen = false;
		toastStore.push(`Email sent to ${composeTo.trim()}`, {
			description: 'Signed with OpenDKIM & encrypted in Sent folder.',
			tone: 'ok'
		});
		await loadMessages(activeFolder, searchQuery);
	}

	async function handleSaveDraft() {
		if (!composeTo.trim() && !composeSubject.trim() && !composeBody.trim()) {
			composeError = 'Write a recipient, subject, or message before saving a draft.';
			return;
		}
		if (liveMode && apiBase !== null) {
			savingDraft = true;
			const res = await saveLiveWebmailDraft(apiBase, {
				to: composeTo.trim(),
				cc: composeCc.trim(),
				subject: composeSubject.trim(),
				body: composeBody
			});
			savingDraft = false;
			if (!res.ok) {
				composeError = res.message;
				return;
			}
			if (res.counts) counts = res.counts;
			composeOpen = false;
			toastStore.push('Draft saved (encrypted in Drafts)', { tone: 'ok' });
			if (activeFolder === 'drafts') await loadMessages('drafts', searchQuery);
			return;
		}
		const now = Math.floor(Date.now() / 1000);
		const draftMsg: WebmailMessageDetail = {
			id: `mock-draft-${Date.now()}`,
			folder: 'drafts',
			from: signedInMailbox,
			to: composeTo.trim() || '(no recipient)',
			cc: composeCc.trim(),
			subject: composeSubject.trim() || '(Draft)',
			date: 'Just now',
			timestamp: now,
			messageId: `<draft.${now}@vpanel.dev>`,
			textBody: composeBody,
			htmlBody: null,
			unread: false,
			hasDkim: false,
			headers: [],
			rawHeaders: `From: ${signedInMailbox}\nTo: ${composeTo.trim()}\nSubject: ${composeSubject.trim()}`,
			attachments: [],
			sizeBytes: composeBody.length + 128
		};
		mockMessages[signedInMailbox] = [draftMsg, ...ensureMockSeed(signedInMailbox)];
		counts = computeMockCounts(signedInMailbox);
		composeOpen = false;
		toastStore.push('Draft saved', { tone: 'ok' });
		if (activeFolder === 'drafts') await loadMessages('drafts', searchQuery);
	}

	function resumeDraft(detail: WebmailMessageDetail) {
		composeError = '';
		toTouched = false;
		subjectTouched = false;
		composeAttachments = [];
		composeTo = detail.to === '(no recipient)' ? '' : detail.to;
		composeCc = detail.cc;
		composeSubject = detail.subject === '(Draft)' ? '' : detail.subject;
		composeBody = detail.textBody;
		composeInReplyTo = undefined;
		composeOpen = true;
	}

	async function handleMarkAllRead() {
		if (liveMode && apiBase !== null) {
			const res = await markAllLiveWebmailRead(apiBase, activeFolder);
			if (res.ok) {
				if (res.counts) counts = res.counts;
				messages = messages.map((m) => ({ ...m, unread: false }));
				toastStore.push(res.message, { tone: 'ok' });
			}
			return;
		}
		for (const m of ensureMockSeed(signedInMailbox)) {
			if (m.folder === activeFolder) m.unread = false;
		}
		counts = computeMockCounts(signedInMailbox);
		messages = messages.map((m) => ({ ...m, unread: false }));
		toastStore.push(`Marked all messages in ${activeFolder} as read`, { tone: 'ok' });
	}

	async function handleEmptyFolder(folder: 'trash' | 'junk') {
		const ok = await confirmStore.ask({
			title: `Empty ${folder === 'trash' ? 'Trash' : 'Junk'} Permanently?`,
			description: `Permanently deletes every encrypted message in ${folder}. This action cannot be undone.`,
			target: `${signedInMailbox} / ${folder}`,
			confirmLabel: `Empty ${folder === 'trash' ? 'Trash' : 'Junk'}`
		});
		if (!ok) return;
		if (liveMode && apiBase !== null) {
			const res = await emptyLiveWebmailFolder(apiBase, folder);
			if (res.ok) {
				if (res.counts) counts = res.counts;
				selectedId = null;
				activeDetail = null;
				toastStore.push(res.message, { tone: 'info' });
				await loadMessages(activeFolder, searchQuery);
			}
			return;
		}
		mockMessages[signedInMailbox] = ensureMockSeed(signedInMailbox).filter((m) => m.folder !== folder);
		selectedId = null;
		activeDetail = null;
		counts = computeMockCounts(signedInMailbox);
		toastStore.push(`Emptied ${folder}`, { tone: 'info' });
		await loadMessages(activeFolder, searchQuery);
	}

	async function handleSetupTotp() {
		if (liveMode && apiBase !== null) {
			totpBusy = true;
			const res = await setupLiveWebmailTotp(apiBase);
			totpBusy = false;
			if (res.ok && res.secret) {
				totpSetupSecret = res.secret;
				totpSetupUri = res.otpauthUri ?? null;
				toastStore.push('2FA Secret Generated', { description: res.message, tone: 'ok' });
			} else {
				toastStore.push(res.message, { tone: 'danger' });
			}
			return;
		}
		totpSetupSecret = 'JBSWY3DPEHPK3PXPJBSWY3DPEHPK3PXP';
		totpSetupUri = `otpauth://totp/vPanel%20Webmail:${signedInMailbox}?secret=${totpSetupSecret}&issuer=vPanel%20Webmail`;
	}

	async function handleVerifyTotp(e: SubmitEvent) {
		e.preventDefault();
		if (liveMode && apiBase !== null) {
			totpBusy = true;
			const res = await verifyLiveWebmailTotp(apiBase, totpVerifyCode.trim());
			totpBusy = false;
			if (res.ok) {
				mailboxTotpEnabled = true;
				totpSetupSecret = null;
				totpSetupUri = null;
				totpVerifyCode = '';
				toastStore.push(res.message, { tone: 'ok' });
			} else {
				toastStore.push(res.message, { tone: 'danger' });
			}
			return;
		}
		mailboxTotpEnabled = true;
		totpSetupSecret = null;
		totpSetupUri = null;
		totpVerifyCode = '';
		toastStore.push('2FA Authenticator enabled (demo)', { tone: 'ok' });
	}

	async function handleDisableTotp(e: SubmitEvent) {
		e.preventDefault();
		if (liveMode && apiBase !== null) {
			totpBusy = true;
			const res = await disableLiveWebmailTotp(apiBase, {
				password: totpDisablePw,
				code: totpDisableCode.trim()
			});
			totpBusy = false;
			if (res.ok) {
				mailboxTotpEnabled = false;
				totpDisablePw = '';
				totpDisableCode = '';
				toastStore.push(res.message, { tone: 'info' });
			} else {
				toastStore.push(res.message, { tone: 'danger' });
			}
			return;
		}
		mailboxTotpEnabled = false;
		totpDisablePw = '';
		totpDisableCode = '';
		toastStore.push('2FA Authenticator disabled (demo)', { tone: 'info' });
	}

	async function openSettingsModal() {
		settingsOpen = true;
		settingsTab = 'security';
		currentPw = '';
		nextPw = '';
		pwError = '';
		rotatedRecoveryKey = null;
		if (liveMode && apiBase !== null) {
			loadingSieve = true;
			const res = await fetchLiveWebmailSieve(apiBase);
			loadingSieve = false;
			if (res.ok && res.autoResponder) {
				oooEnabled = res.autoResponder.enabled;
				oooSubject = res.autoResponder.subject;
				oooBody = res.autoResponder.body;
				oooStart = res.autoResponder.startDate ?? '';
				oooEnd = res.autoResponder.endDate ?? '';
				sieveRules = res.rules;
			}
		}
	}

	async function handleChangeOwnPassword(e: SubmitEvent) {
		e.preventDefault();
		pwError = '';
		rotatedRecoveryKey = null;
		if (nextPw.trim().length < 8) {
			pwError = 'New password must be at least 8 characters.';
			return;
		}
		if (liveMode && apiBase !== null) {
			changingPw = true;
			const res = await changeLiveWebmailPassword(apiBase, {
				currentPassword: currentPw,
				newPassword: nextPw.trim()
			});
			changingPw = false;
			if (!res.ok) {
				pwError = res.message;
				return;
			}
			rotatedRecoveryKey = res.recoveryKey ?? null;
			currentPw = '';
			nextPw = '';
			toastStore.push('Password rotated & EC P-256 key re-encrypted', { tone: 'ok' });
			return;
		}
		rotatedRecoveryKey = 'VPMAIL-ROT8-DEMO-4920-SAFE';
		currentPw = '';
		nextPw = '';
		toastStore.push('Password rotated (demo)', { tone: 'ok' });
	}

	async function handleSaveSelfOoo(e: SubmitEvent) {
		e.preventDefault();
		if (liveMode && apiBase !== null) {
			savingOoo = true;
			const res = await saveLiveWebmailAutoResponder(apiBase, {
				enabled: oooEnabled,
				subject: oooSubject,
				body: oooBody,
				startDate: oooStart || undefined,
				endDate: oooEnd || undefined
			});
			savingOoo = false;
			toastStore.push(res.message, { tone: res.ok ? 'ok' : 'danger' });
			return;
		}
		toastStore.push('Saved Out-of-Office auto-responder', { tone: 'ok' });
	}

	async function handleAddSelfSieve(e: SubmitEvent) {
		e.preventDefault();
		if (!newRuleName.trim() || !newRuleValue.trim()) return;
		if (liveMode && apiBase !== null) {
			const res = await createLiveWebmailSieveRule(apiBase, {
				name: newRuleName.trim(),
				matchField: newRuleField,
				matchValue: newRuleValue.trim(),
				action: newRuleAction,
				target: newRuleTarget.trim() || undefined
			});
			if (res.ok && res.rule) {
				sieveRules = [...sieveRules, res.rule];
				newRuleName = '';
				newRuleValue = '';
				toastStore.push(res.message, { tone: 'ok' });
			} else {
				toastStore.push(res.message, { tone: 'danger' });
			}
			return;
		}
		sieveRules = [
			...sieveRules,
			{
				id: `sv-${Date.now()}`,
				mailbox: signedInMailbox,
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

	async function handleDeleteSelfSieve(ruleId: string) {
		if (liveMode && apiBase !== null) {
			const res = await deleteLiveWebmailSieveRule(apiBase, ruleId);
			if (res.ok) {
				sieveRules = sieveRules.filter((r) => r.id !== ruleId);
				toastStore.push('Filter rule removed', { tone: 'info' });
			}
			return;
		}
		sieveRules = sieveRules.filter((r) => r.id !== ruleId);
	}

	async function copyText(val: string, label: string) {
		try {
			await navigator.clipboard.writeText(val);
			toastStore.push(`${label} copied`, { tone: 'ok' });
		} catch {
			toastStore.push('Copy failed — please copy manually', { tone: 'warn' });
		}
	}

	function formatBytes(bytes: number): string {
		if (bytes < 1024) return `${bytes} B`;
		if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
		return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
	}
</script>

<svelte:head>
	<title>{authenticated ? `${signedInMailbox} — vPanel Webmail` : 'Sign In — vPanel Zero-Access Webmail'}</title>
</svelte:head>

<div class="min-h-dvh flex flex-col" style="background: var(--bg-canvas); color: var(--text-primary);">
	<!-- Standalone Zero-Trust Topbar -->
	<header
		class="sticky top-0 z-20 flex h-14 items-center justify-between gap-3 border-b px-4 lg:px-6"
		style="background: var(--bg-surface); border-color: var(--border-subtle);"
	>
		<div class="flex items-center gap-2.5 min-w-0">
			<div
				class="flex size-8 shrink-0 items-center justify-center rounded-lg font-mono text-xs font-bold"
				style="background: var(--text-primary); color: var(--bg-canvas);"
			>
				vM
			</div>
			<div class="min-w-0">
				<div class="flex items-center gap-2">
					<span class="text-sm font-semibold tracking-tight">vPanel Webmail</span>
					<Badge tone="ok" dot>Zero-Access</Badge>
				</div>
				{#if authenticated}
					<p class="truncate font-mono text-[11px]" style="color: var(--text-secondary);">
						{signedInMailbox}
					</p>
				{/if}
			</div>
		</div>

		<div class="flex items-center gap-2">
			<button
				type="button"
				class="vp-btn vp-btn-ghost p-2"
				aria-label="Toggle color theme"
				onclick={() => themeStore.toggleQuick()}
			>
				{#if themeStore.resolved === 'dark'}
					<Sun size={15} />
				{:else}
					<Moon size={15} />
				{/if}
			</button>

			{#if authenticated}
				<button type="button" class="vp-btn vp-btn-secondary text-xs" onclick={() => void openSettingsModal()}>
					<Settings size={14} />
					<span class="hidden sm:inline">Security &amp; Filters</span>
				</button>
				<button type="button" class="vp-btn vp-btn-primary text-xs" onclick={() => openCompose()}>
					<PenSquare size={14} />
					Compose
				</button>
				<button
					type="button"
					class="vp-btn vp-btn-ghost text-xs"
					aria-label="Sign out of Webmail"
					onclick={() => (logoutConfirmOpen = true)}
				>
					<LogOut size={14} />
					<span class="hidden sm:inline">Sign Out</span>
				</button>
			{/if}
		</div>
	</header>

	{#if checkingSession}
		<div class="flex flex-1 items-center justify-center p-6">
			<p class="text-xs animate-pulse" style="color: var(--text-secondary);">
				Verifying isolated Webmail session…
			</p>
		</div>
	{:else if !authenticated}
		<!-- Standalone Zero-Trust Login / Recovery Card -->
		<main class="flex flex-1 items-center justify-center px-4 py-10">
			<div class="vp-card w-full max-w-md p-6 space-y-5">
				<div class="space-y-1.5 text-center">
					<div
						class="mx-auto flex size-11 items-center justify-center rounded-2xl border"
						style="background: var(--ok-soft); border-color: color-mix(in srgb, var(--ok) 30%, transparent); color: var(--ok);"
					>
						<Lock size={20} />
					</div>
					<h1 class="text-lg font-semibold tracking-tight">Encrypted Webmail</h1>
					<p class="text-xs" style="color: var(--text-secondary);">
						Sign in directly with your mailbox credentials. Server admins cannot access your inbox.
					</p>
				</div>

				<!-- Sign In / Recover Tabs -->
				<div
					class="grid grid-cols-2 rounded-lg border p-0.5 text-xs"
					style="background: var(--bg-surface-subtle); border-color: var(--border-subtle);"
					role="tablist"
				>
					<button
						type="button"
						role="tab"
						aria-selected={authTab === 'login'}
						class="rounded-md py-1.5 font-medium transition-colors"
						style={authTab === 'login'
							? 'background: var(--bg-surface); color: var(--text-primary); box-shadow: var(--shadow-sm);'
							: 'color: var(--text-secondary);'}
						onclick={() => (authTab = 'login')}
					>
						Mailbox Sign In
					</button>
					<button
						type="button"
						role="tab"
						aria-selected={authTab === 'recover'}
						class="rounded-md py-1.5 font-medium transition-colors"
						style={authTab === 'recover'
							? 'background: var(--bg-surface); color: var(--text-primary); box-shadow: var(--shadow-sm);'
							: 'color: var(--text-secondary);'}
						onclick={() => (authTab = 'recover')}
					>
						Recovery Key
					</button>
				</div>

				{#if authTab === 'login'}
					<form onsubmit={handleLogin} class="space-y-4 text-xs">
						{#if loginError}
							<div
								role="alert"
								class="rounded-lg border px-3 py-2 text-xs font-medium"
								style="background: var(--danger-soft); border-color: color-mix(in srgb, var(--danger) 35%, transparent); color: var(--danger);"
							>
								{loginError}
							</div>
						{/if}

						<div class="space-y-1">
							<label for="wm-email" class="block font-medium">Email Address</label>
							<input
								id="wm-email"
								type="email"
								required
								autocomplete="username"
								bind:value={loginEmail}
								placeholder="you@yourdomain.test"
								class="vp-input w-full font-mono"
							/>
						</div>

						<div class="space-y-1">
							<label for="wm-password" class="block font-medium">Mailbox Password</label>
							<input
								id="wm-password"
								type="password"
								required
								autocomplete="current-password"
								bind:value={loginPassword}
								placeholder="Enter your mailbox password"
								class="vp-input w-full"
							/>
						</div>

						{#if loginTotpRequired}
							<div class="space-y-1">
								<label for="wm-totp" class="block font-medium">6-Digit 2FA Authenticator Code</label>
								<input
									id="wm-totp"
									type="text"
									inputmode="numeric"
									pattern="[0-9]{6}"
									maxlength="6"
									required
									autocomplete="one-time-code"
									bind:value={loginTotpCode}
									placeholder="123456"
									class="vp-input w-full font-mono tracking-widest"
								/>
							</div>
						{/if}

						<button
							type="submit"
							class="vp-btn vp-btn-primary w-full justify-center py-2.5 text-xs"
							disabled={loggingIn}
						>
							<Lock size={14} />
							{loggingIn ? 'Unlocking Mailbox…' : 'Sign In & Unlock Inbox'}
						</button>
					</form>
				{:else}
					<form onsubmit={handleRecoverVault} class="space-y-3.5 text-xs">
						{#if recoverError}
							<div
								role="alert"
								class="rounded-lg border px-3 py-2 text-xs font-medium"
								style="background: var(--danger-soft); border-color: color-mix(in srgb, var(--danger) 35%, transparent); color: var(--danger);"
							>
								{recoverError}
							</div>
						{/if}

						{#if recoveredNewKey}
							<div
								class="rounded-xl border p-3 space-y-2"
								style="background: var(--ok-soft); border-color: color-mix(in srgb, var(--ok) 30%, transparent);"
							>
								<p class="font-semibold" style="color: var(--ok);">
									Vault Unlocked! Save Your New Recovery Key
								</p>
								<div
									class="flex items-center justify-between gap-2 rounded-lg border px-2.5 py-2 font-mono text-[11px]"
									style="background: var(--bg-surface); border-color: var(--border-subtle);"
								>
									<span class="select-all break-all font-semibold">{recoveredNewKey}</span>
									<button
										type="button"
										class="vp-btn vp-btn-secondary px-2 py-1 text-[11px] shrink-0"
										onclick={() => recoveredNewKey && void copyText(recoveredNewKey, 'Recovery Key')}
									>
										<Copy size={11} />
										Copy
									</button>
								</div>
								<button
									type="button"
									class="vp-btn vp-btn-primary w-full justify-center text-xs"
									onclick={() => (authTab = 'login')}
								>
									Continue to Sign In →
								</button>
							</div>
						{/if}

						<div class="space-y-1">
							<label for="rec-email" class="block font-medium">Email Address</label>
							<input
								id="rec-email"
								type="email"
								required
								bind:value={recoverEmail}
								placeholder="you@yourdomain.test"
								class="vp-input w-full font-mono"
							/>
						</div>
						<div class="space-y-1">
							<label for="rec-key" class="block font-medium">Zero-Access Recovery Key</label>
							<input
								id="rec-key"
								type="text"
								required
								bind:value={recoverKey}
								placeholder="VPMAIL-XXXX-XXXX-XXXX-XXXX"
								class="vp-input w-full font-mono"
							/>
						</div>
						<div class="space-y-1">
							<label for="rec-new-pw" class="block font-medium">New Mailbox Password (min 8 chars)</label>
							<input
								id="rec-new-pw"
								type="password"
								minlength="8"
								required
								bind:value={recoverNewPassword}
								placeholder="Choose a new strong password"
								class="vp-input w-full"
							/>
						</div>
						<button
							type="submit"
							class="vp-btn vp-btn-primary w-full justify-center py-2.5 text-xs"
							disabled={recovering}
						>
							<KeyRound size={14} />
							{recovering ? 'Re-encrypting EC P-256 Key…' : 'Unlock & Rotate Password'}
						</button>
					</form>
				{/if}

				<div
					class="rounded-xl border p-3 text-[11px] leading-relaxed"
					style="background: var(--bg-surface-subtle); border-color: var(--border-subtle); color: var(--text-secondary);"
				>
					<strong style="color: var(--text-primary);">Zero-Access Storage:</strong>
					Every email is encrypted on disk with a per-mailbox EC P-256 keypair (<code class="font-mono">Dovecot mail_crypt</code>) unlocked solely in RAM during your authenticated session.
				</div>
			</div>
		</main>
	{:else}
		<!-- Authenticated 2-Pane Isolated Mailbox View -->
		<main class="mx-auto flex w-full max-w-7xl flex-1 flex-col gap-4 p-4 lg:p-6">
			<!-- Toolbar: Folder Tabs + Search + Encryption Badge -->
			<div class="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
				<div
					class="inline-flex flex-wrap rounded-xl border p-1 text-xs"
					style="background: var(--bg-surface-subtle); border-color: var(--border-subtle);"
					role="tablist"
					aria-label="Webmail folders"
				>
					{#each [
						{ id: 'inbox' as const, label: 'Inbox', count: counts.inbox, unread: counts.inboxUnread, icon: Inbox },
						{ id: 'sent' as const, label: 'Sent', count: counts.sent, unread: 0, icon: Send },
						{ id: 'drafts' as const, label: 'Drafts', count: counts.drafts, unread: 0, icon: FileEdit },
						{ id: 'junk' as const, label: 'Junk', count: counts.junk, unread: 0, icon: AlertTriangle },
						{ id: 'trash' as const, label: 'Trash', count: counts.trash, unread: 0, icon: Trash2 }
					] as f (f.id)}
						<button
							type="button"
							role="tab"
							aria-selected={activeFolder === f.id}
							onclick={() => {
								activeFolder = f.id;
								selectedId = null;
								activeDetail = null;
							}}
							class="inline-flex items-center gap-1.5 rounded-lg px-3 py-1.5 font-medium transition-colors"
							style={activeFolder === f.id
								? 'background: var(--bg-surface); color: var(--text-primary); box-shadow: var(--shadow-sm);'
								: 'color: var(--text-secondary);'}
						>
							<f.icon size={13} />
							<span>{f.label}</span>
							<span class="font-mono text-[10px]" style="color: var(--text-muted);">
								{f.unread > 0 ? `${f.unread}/${f.count}` : f.count}
							</span>
						</button>
					{/each}
				</div>

				<div class="flex flex-wrap items-center gap-2">
					<div class="relative flex-1 sm:w-64">
						<Search
							size={13}
							class="pointer-events-none absolute left-2.5 top-1/2 -translate-y-1/2"
							style="color: var(--text-muted);"
						/>
						<input
							type="search"
							bind:value={searchQuery}
							placeholder="Search messages…"
							aria-label="Search mailbox messages"
							class="vp-input w-full pl-8 text-xs"
						/>
					</div>
					<button
						type="button"
						class="vp-btn vp-btn-secondary text-xs"
						onclick={() => void loadMessages(activeFolder, searchQuery)}
					>
						<RefreshCw size={13} />
						Refresh
					</button>
					{#if activeFolder === 'inbox' || activeFolder === 'junk'}
						<button
							type="button"
							class="vp-btn vp-btn-secondary text-xs"
							onclick={() => void handleMarkAllRead()}
						>
							<CheckCheck size={13} />
							Mark All Read
						</button>
					{/if}
					{#if activeFolder === 'trash' || activeFolder === 'junk'}
						<button
							type="button"
							class="vp-btn vp-btn-ghost text-xs"
							style="color: var(--danger);"
							onclick={() => void handleEmptyFolder(activeFolder === 'trash' ? 'trash' : 'junk')}
						>
							<Trash2 size={13} />
							Empty {activeFolder === 'trash' ? 'Trash' : 'Junk'}
						</button>
					{/if}
				</div>
			</div>

			<!-- 2-Pane Reader Layout -->
			<div class="grid flex-1 grid-cols-1 gap-4 lg:grid-cols-12">
				<!-- Message List -->
				<section class="vp-card flex flex-col overflow-hidden lg:col-span-5">
					<div
						class="flex items-center justify-between border-b px-3.5 py-2.5 text-xs"
						style="border-color: var(--border-subtle); background: var(--bg-surface-subtle);"
					>
						<span class="font-semibold capitalize">{activeFolder} ({messages.length})</span>
						<span class="inline-flex items-center gap-1 font-mono text-[10px]" style="color: var(--ok);">
							<Lock size={10} />
							{mailboxEncrypted ? 'EC P-256 Encrypted' : 'Protected'} · {usedMb} MB / {quotaGb} GB
						</span>
					</div>

					<div class="divide-y overflow-y-auto max-h-[68vh]" style="border-color: var(--border-subtle);">
						{#if loadingList}
							<div class="space-y-2.5 p-4" aria-busy="true">
								<div class="vp-skeleton h-14 w-full rounded-lg"></div>
								<div class="vp-skeleton h-14 w-full rounded-lg"></div>
							</div>
						{:else if messages.length === 0}
							<div class="flex flex-col items-center justify-center p-10 text-center text-xs" style="color: var(--text-muted);">
								<Mail size={24} class="mb-2 opacity-40" />
								<p>No messages in {activeFolder}.</p>
							</div>
						{:else}
							{#each messages as msg (msg.id)}
								<button
									type="button"
									onclick={() => void openMessage(msg)}
									class="w-full px-4 py-3 text-left transition-colors"
									style={selectedId === msg.id
										? 'background: var(--accent-soft);'
										: msg.unread
											? 'background: var(--bg-surface);'
											: 'background: transparent;'}
								>
									<div class="flex items-center justify-between gap-2">
										<span
											class="truncate font-mono text-xs {msg.unread ? 'font-bold' : 'font-medium'}"
											style="color: var(--text-primary);"
										>
											{activeFolder === 'sent' ? `To: ${msg.to}` : msg.from}
										</span>
										<span class="shrink-0 font-mono text-[10px]" style="color: var(--text-muted);">
											{msg.date.slice(0, 16)}
										</span>
									</div>
									<div class="mt-0.5 flex items-center gap-1.5">
										{#if msg.unread}
											<span class="size-2 shrink-0 rounded-full" style="background: var(--accent);"></span>
										{/if}
										<p class="truncate text-xs {msg.unread ? 'font-semibold' : ''}">
											{msg.subject}
										</p>
										{#if msg.hasDkim}
											<ShieldCheck size={12} class="shrink-0" style="color: var(--ok);" />
										{/if}
										{#if (msg.attachmentCount ?? 0) > 0}
											<Paperclip size={11} class="shrink-0" style="color: var(--text-muted);" />
										{/if}
									</div>
									<p class="mt-0.5 truncate text-[11px]" style="color: var(--text-secondary);">
										{msg.snippet}
									</p>
								</button>
							{/each}
						{/if}
					</div>
				</section>

				<!-- Message Reading Pane -->
				<section class="vp-card flex flex-col overflow-hidden lg:col-span-7">
					{#if loadingMessage}
						<div class="space-y-3 p-6" aria-busy="true">
							<div class="vp-skeleton h-6 w-2/3 rounded"></div>
							<div class="vp-skeleton h-4 w-1/2 rounded"></div>
							<div class="vp-skeleton h-40 w-full rounded"></div>
						</div>
					{:else if !activeDetail}
						<div class="flex flex-1 flex-col items-center justify-center p-12 text-center text-xs" style="color: var(--text-muted);">
							<MailOpen size={28} class="mb-2 opacity-40" />
							<p>Select a message to decrypt &amp; read, or click <strong>Compose</strong>.</p>
						</div>
					{:else}
						<div class="flex flex-wrap items-center justify-between gap-2 border-b px-4 py-3" style="border-color: var(--border-subtle); background: var(--bg-surface-subtle);">
							<div class="flex flex-wrap items-center gap-1.5">
								{#if activeFolder === 'drafts'}
									<button
										type="button"
										class="vp-btn vp-btn-primary px-2.5 py-1 text-xs"
										onclick={() => activeDetail && resumeDraft(activeDetail)}
									>
										<FileEdit size={12} />
										Resume Draft
									</button>
								{:else}
									<button
										type="button"
										class="vp-btn vp-btn-primary px-2.5 py-1 text-xs"
										onclick={() => activeDetail && openCompose(activeDetail)}
									>
										<Reply size={12} />
										Reply
									</button>
								{/if}
								<button
									type="button"
									class="vp-btn vp-btn-secondary px-2.5 py-1 text-xs"
									onclick={() => activeDetail && void toggleUnread(activeDetail)}
								>
									<MailOpen size={12} />
									{activeDetail.unread ? 'Mark Read' : 'Mark Unread'}
								</button>
								<button
									type="button"
									class="vp-btn vp-btn-secondary px-2.5 py-1 text-xs"
									onclick={() => (showRawHeaders = !showRawHeaders)}
								>
									<Code2 size={12} />
									Headers
								</button>
								{#if activeDetail.htmlBody}
									<button
										type="button"
										class="vp-btn vp-btn-secondary px-2.5 py-1 text-xs"
										onclick={() => (renderHtmlMode = !renderHtmlMode)}
									>
										{renderHtmlMode ? 'Plain Text' : 'Safe HTML'}
									</button>
								{/if}
							</div>

							<button
								type="button"
								class="vp-btn vp-btn-ghost px-2 py-1 text-xs"
								style="color: var(--danger);"
								onclick={() => activeDetail && void deleteMessage(activeDetail)}
							>
								<Trash2 size={13} />
								{activeFolder === 'trash' ? 'Delete Forever' : 'Trash'}
							</button>
						</div>

						<div class="space-y-4 overflow-y-auto p-5 max-h-[62vh]">
							<div class="space-y-2 border-b pb-4" style="border-color: var(--border-subtle);">
								<div class="flex flex-wrap items-center justify-between gap-2">
									<h2 class="text-base font-semibold">{activeDetail.subject}</h2>
									<div class="flex items-center gap-1.5">
										{#if activeDetail.hasDkim}
											<Badge tone="ok">
												<ShieldCheck size={11} />
												DKIM Signed{activeDetail.dkimDomain ? ` (${activeDetail.dkimDomain})` : ''}
											</Badge>
										{/if}
										<Badge tone="neutral">{formatBytes(activeDetail.sizeBytes)}</Badge>
									</div>
								</div>
								<div class="grid gap-1 font-mono text-xs" style="color: var(--text-secondary);">
									<div><strong style="color: var(--text-primary);">From:</strong> {activeDetail.from}</div>
									<div><strong style="color: var(--text-primary);">To:</strong> {activeDetail.to}</div>
									{#if activeDetail.cc}
										<div><strong style="color: var(--text-primary);">Cc:</strong> {activeDetail.cc}</div>
									{/if}
									<div><strong style="color: var(--text-primary);">Date:</strong> {activeDetail.date}</div>
								</div>
							</div>

							{#if showRawHeaders}
								<pre
									class="max-h-52 overflow-auto rounded-xl border p-3 font-mono text-[11px] leading-relaxed"
									style="background: var(--bg-terminal); color: #e4e4e7; border-color: #27272a; color-scheme: dark;"
								>{activeDetail.rawHeaders}</pre>
							{/if}

							{#if activeDetail.attachments && activeDetail.attachments.length > 0}
								<div class="flex flex-wrap gap-2">
									{#each activeDetail.attachments as att (att.index)}
										{#if liveMode && apiBase !== null}
											<a
												href={webmailAttachmentDownloadUrl(apiBase, activeDetail.id, att.index, activeFolder)}
												download={att.filename}
												class="vp-btn vp-btn-secondary px-2.5 py-1 text-xs font-mono"
											>
												<Download size={12} />
												{att.filename} ({formatBytes(att.sizeBytes)})
											</a>
										{:else}
											<span class="vp-btn vp-btn-secondary px-2.5 py-1 text-xs font-mono">
												<Paperclip size={12} />
												{att.filename} ({formatBytes(att.sizeBytes)})
											</span>
										{/if}
									{/each}
								</div>
							{/if}

							{#if renderHtmlMode && activeDetail.htmlBody}
								<div
									bind:this={htmlContainer}
									class="prose prose-sm max-w-none text-sm leading-relaxed"
								></div>
							{:else}
								<pre class="whitespace-pre-wrap font-sans text-sm leading-relaxed">{activeDetail.textBody}</pre>
							{/if}
						</div>
					{/if}
				</section>
			</div>
		</main>
	{/if}
</div>

<!-- Compose Email Modal -->
<Modal
	open={composeOpen}
	title="Compose Encrypted Email"
	subtitle={`Sending as ${signedInMailbox} via Postfix :587 + OpenDKIM`}
	size="lg"
	onclose={() => (composeOpen = false)}
>
	<form id="standalone-webmail-compose" onsubmit={handleSendEmail} class="space-y-3.5 text-xs">
		{#if composeError}
			<div
				role="alert"
				class="rounded-lg border px-3 py-2 font-medium"
				style="background: var(--danger-soft); border-color: color-mix(in srgb, var(--danger) 35%, transparent); color: var(--danger);"
			>
				{composeError}
			</div>
		{/if}

		<div class="grid gap-3 sm:grid-cols-2">
			<div class="space-y-1">
				<label for="wm-compose-to" class="block font-medium">To</label>
				<input
					id="wm-compose-to"
					type="email"
					required
					bind:value={composeTo}
					onblur={() => (toTouched = true)}
					placeholder="recipient@example.test"
					class="vp-input w-full font-mono"
				/>
				{#if toTouched && !composeTo.includes('@')}
					<p class="text-[11px]" style="color: var(--danger);">Valid email required.</p>
				{/if}
			</div>
			<div class="space-y-1">
				<label for="wm-compose-cc" class="block font-medium">Cc (optional)</label>
				<input
					id="wm-compose-cc"
					type="text"
					bind:value={composeCc}
					placeholder="team@example.test"
					class="vp-input w-full font-mono"
				/>
			</div>
		</div>

		<div class="space-y-1">
			<label for="wm-compose-subject" class="block font-medium">Subject</label>
			<input
				id="wm-compose-subject"
				type="text"
				required
				bind:value={composeSubject}
				onblur={() => (subjectTouched = true)}
				placeholder="Message subject"
				class="vp-input w-full"
			/>
			{#if subjectTouched && !composeSubject.trim()}
				<p class="text-[11px]" style="color: var(--danger);">Subject is required.</p>
			{/if}
		</div>

		<div class="space-y-1">
			<label for="wm-compose-body" class="block font-medium">Message</label>
			<textarea
				id="wm-compose-body"
				rows="7"
				bind:value={composeBody}
				placeholder="Write your email…"
				class="vp-input w-full font-sans text-xs"
			></textarea>
		</div>

		<div class="space-y-2">
			<div class="flex items-center justify-between">
				<span class="font-medium">Attachments ({composeAttachments.length}/5 · max 5 MB each)</span>
				<label class="vp-btn vp-btn-secondary cursor-pointer px-2.5 py-1 text-xs">
					<Paperclip size={12} />
					Attach File
					<input type="file" multiple class="sr-only" onchange={handleAttachmentFiles} />
				</label>
			</div>
			{#if composeAttachments.length > 0}
				<div class="flex flex-wrap gap-1.5">
					{#each composeAttachments as att, idx (idx)}
						<span
							class="inline-flex items-center gap-1.5 rounded-lg border px-2.5 py-1 font-mono text-[11px]"
							style="background: var(--bg-surface-subtle); border-color: var(--border-subtle);"
						>
							{att.filename} ({formatBytes(att.sizeBytes)})
							<button
								type="button"
								aria-label="Remove attachment {att.filename}"
								onclick={() => (composeAttachments = composeAttachments.filter((_, i) => i !== idx))}
							>
								<X size={11} />
							</button>
						</span>
					{/each}
				</div>
			{/if}
		</div>
	</form>

	{#snippet footer()}
		<button type="button" class="vp-btn vp-btn-secondary" onclick={() => (composeOpen = false)}>
			Cancel
		</button>
		<button
			type="button"
			class="vp-btn vp-btn-secondary"
			disabled={savingDraft || sending}
			onclick={() => void handleSaveDraft()}
		>
			<FileEdit size={13} />
			{savingDraft ? 'Saving…' : 'Save Draft'}
		</button>
		<button
			type="submit"
			form="standalone-webmail-compose"
			class="vp-btn vp-btn-primary"
			disabled={sending}
		>
			<Send size={13} />
			{sending ? 'Sending…' : 'Send Email'}
		</button>
	{/snippet}
</Modal>

<!-- Self-Service Security (Change Password + Recovery Key) & Filters (OOO + Sieve) Modal -->
<Modal
	open={settingsOpen}
	title="Mailbox Security & Filters"
	subtitle={`Zero-Access settings for ${signedInMailbox}`}
	size="lg"
	onclose={() => (settingsOpen = false)}
>
	<div class="space-y-4 text-xs">
		<div
			class="inline-flex rounded-lg border p-0.5"
			style="background: var(--bg-surface-subtle); border-color: var(--border-subtle);"
			role="tablist"
		>
			<button
				type="button"
				role="tab"
				aria-selected={settingsTab === 'security'}
				class="inline-flex items-center gap-1.5 rounded-md px-3 py-1.5 font-medium"
				style={settingsTab === 'security'
					? 'background: var(--bg-surface); color: var(--text-primary); box-shadow: var(--shadow-sm);'
					: 'color: var(--text-secondary);'}
				onclick={() => (settingsTab = 'security')}
			>
				<KeyRound size={13} />
				Password &amp; Recovery Key
			</button>
			<button
				type="button"
				role="tab"
				aria-selected={settingsTab === 'filters'}
				class="inline-flex items-center gap-1.5 rounded-md px-3 py-1.5 font-medium"
				style={settingsTab === 'filters'
					? 'background: var(--bg-surface); color: var(--text-primary); box-shadow: var(--shadow-sm);'
					: 'color: var(--text-secondary);'}
				onclick={() => (settingsTab = 'filters')}
			>
				<Filter size={13} />
				Out-of-Office &amp; Sieve Rules
			</button>
		</div>

		{#if settingsTab === 'security'}
			<form onsubmit={handleChangeOwnPassword} class="vp-card-subtle space-y-3 p-4">
				<p style="color: var(--text-secondary);">
					Changing your password here re-encrypts your personal Dovecot EC P-256 private key cleanly —
					<strong>all existing encrypted emails remain readable</strong> and a fresh Recovery Key is generated.
				</p>
				{#if pwError}
					<div
						role="alert"
						class="rounded-lg border px-3 py-2 font-medium"
						style="background: var(--danger-soft); border-color: color-mix(in srgb, var(--danger) 35%, transparent); color: var(--danger);"
					>
						{pwError}
					</div>
				{/if}
				{#if rotatedRecoveryKey}
					<div
						class="rounded-xl border p-3 space-y-2"
						style="background: var(--ok-soft); border-color: color-mix(in srgb, var(--ok) 30%, transparent);"
					>
						<p class="font-semibold" style="color: var(--ok);">
							Save Your New Zero-Access Recovery Key
						</p>
						<div
							class="flex items-center justify-between gap-2 rounded-lg border px-3 py-2 font-mono text-xs"
							style="background: var(--bg-surface); border-color: var(--border-subtle);"
						>
							<span class="select-all break-all font-semibold">{rotatedRecoveryKey}</span>
							<button
								type="button"
								class="vp-btn vp-btn-secondary px-2 py-1 text-xs shrink-0"
								onclick={() => rotatedRecoveryKey && void copyText(rotatedRecoveryKey, 'Recovery Key')}
							>
								<Copy size={12} />
								Copy
							</button>
						</div>
					</div>
				{/if}
				<div class="grid gap-3 sm:grid-cols-2">
					<label class="block space-y-1 font-medium">
						<span>Current Password</span>
						<input type="password" required bind:value={currentPw} class="vp-input w-full" />
					</label>
					<label class="block space-y-1 font-medium">
						<span>New Password (min 8 chars)</span>
						<input type="password" minlength="8" required bind:value={nextPw} class="vp-input w-full" />
					</label>
				</div>
				<div class="flex justify-end">
					<button type="submit" class="vp-btn vp-btn-primary text-xs" disabled={changingPw}>
						<KeyRound size={13} />
						{changingPw ? 'Re-encrypting Key…' : 'Rotate Password & Recovery Key'}
					</button>
				</div>
			</form>

			<!-- Per-Mailbox RFC 6238 TOTP 2FA Section -->
			<div class="vp-card-subtle space-y-3 p-4">
				<div class="flex items-center justify-between gap-2">
					<div class="flex items-center gap-2">
						<Smartphone size={15} style="color: var(--accent);" />
						<div>
							<p class="font-semibold">Two-Factor Authentication (RFC 6238 TOTP)</p>
							<p style="color: var(--text-secondary);">
								Require a 6-digit authenticator code (Google Authenticator, 1Password, Bitwarden) on every Webmail sign-in.
							</p>
						</div>
					</div>
					<Badge tone={mailboxTotpEnabled ? 'ok' : 'neutral'} dot>
						{mailboxTotpEnabled ? '2FA Enabled' : '2FA Off'}
					</Badge>
				</div>

				{#if mailboxTotpEnabled}
					<form onsubmit={handleDisableTotp} class="grid gap-2.5 sm:grid-cols-3 items-end">
						<label class="block space-y-1 font-medium">
							<span>Mailbox Password</span>
							<input type="password" required bind:value={totpDisablePw} class="vp-input w-full" />
						</label>
						<label class="block space-y-1 font-medium">
							<span>Current 6-Digit Code</span>
							<input
								type="text"
								inputmode="numeric"
								maxlength="6"
								required
								bind:value={totpDisableCode}
								placeholder="123456"
								class="vp-input w-full font-mono"
							/>
						</label>
						<button type="submit" class="vp-btn vp-btn-secondary text-xs" disabled={totpBusy}>
							Disable 2FA
						</button>
					</form>
				{:else if totpSetupSecret}
					<div class="space-y-2.5">
						<div class="flex items-center justify-between gap-2 rounded-lg border px-3 py-2 font-mono text-xs" style="background: var(--bg-surface); border-color: var(--border-subtle);">
							<span class="select-all break-all font-semibold">{totpSetupSecret}</span>
							<button
								type="button"
								class="vp-btn vp-btn-secondary px-2 py-1 text-xs shrink-0"
								onclick={() => totpSetupSecret && void copyText(totpSetupSecret, '2FA Secret')}
							>
								<Copy size={12} />
								Copy Secret
							</button>
						</div>
						{#if totpSetupUri}
							<div class="flex items-center justify-between gap-2 text-[11px]" style="color: var(--text-secondary);">
								<span class="truncate font-mono">{totpSetupUri}</span>
								<button
									type="button"
									class="vp-btn vp-btn-ghost px-2 py-0.5 text-[11px] shrink-0"
									onclick={() => totpSetupUri && void copyText(totpSetupUri, 'otpauth URI')}
								>
									Copy URI
								</button>
							</div>
						{/if}
						<form onsubmit={handleVerifyTotp} class="flex flex-wrap gap-2">
							<input
								type="text"
								inputmode="numeric"
								maxlength="6"
								required
								bind:value={totpVerifyCode}
								placeholder="Enter 6-digit code to activate"
								class="vp-input flex-1 font-mono"
							/>
							<button type="submit" class="vp-btn vp-btn-primary text-xs" disabled={totpBusy}>
								Verify &amp; Enable 2FA
							</button>
						</form>
					</div>
				{:else}
					<div class="flex justify-end">
						<button type="button" class="vp-btn vp-btn-secondary text-xs" disabled={totpBusy} onclick={() => void handleSetupTotp()}>
							<Smartphone size={13} />
							Setup 2FA Authenticator
						</button>
					</div>
				{/if}
			</div>
		{:else if loadingSieve}
			<div class="space-y-2" aria-busy="true">
				<div class="vp-skeleton h-10 w-full rounded"></div>
				<div class="vp-skeleton h-20 w-full rounded"></div>
			</div>
		{:else}
			<div class="space-y-4">
				<form onsubmit={handleSaveSelfOoo} class="vp-card-subtle space-y-3 p-3.5">
					<div class="flex items-center justify-between">
						<span class="font-semibold">Out-of-Office Auto-Responder</span>
						<label class="inline-flex items-center gap-2 font-medium">
							<input type="checkbox" bind:checked={oooEnabled} class="size-4 accent-indigo-500" />
							<span>{oooEnabled ? 'Enabled' : 'Disabled'}</span>
						</label>
					</div>
					<div class="grid gap-2 sm:grid-cols-2">
						<label class="block space-y-1">
							<span>Start Date</span>
							<input type="date" bind:value={oooStart} class="vp-input w-full font-mono text-xs" />
						</label>
						<label class="block space-y-1">
							<span>End Date</span>
							<input type="date" bind:value={oooEnd} class="vp-input w-full font-mono text-xs" />
						</label>
					</div>
					<label class="block space-y-1">
						<span>Subject</span>
						<input type="text" bind:value={oooSubject} class="vp-input w-full" />
					</label>
					<label class="block space-y-1">
						<span>Message</span>
						<textarea rows="3" bind:value={oooBody} class="vp-input w-full"></textarea>
					</label>
					<div class="flex justify-end">
						<button type="submit" class="vp-btn vp-btn-primary text-xs" disabled={savingOoo}>
							<Save size={12} />
							{savingOoo ? 'Saving…' : 'Save Auto-Responder'}
						</button>
					</div>
				</form>

				<div class="space-y-2">
					<h4 class="font-semibold">Inbox Filter Rules ({sieveRules.length})</h4>
					<form onsubmit={handleAddSelfSieve} class="grid gap-2 sm:grid-cols-5">
						<input type="text" required bind:value={newRuleName} placeholder="Rule name" class="vp-input font-mono text-xs" />
						<select bind:value={newRuleField} class="vp-input font-mono text-xs">
							<option value="subject">Subject contains</option>
							<option value="from">From contains</option>
							<option value="to">To contains</option>
						</select>
						<input type="text" required bind:value={newRuleValue} placeholder="Invoice" class="vp-input font-mono text-xs" />
						<select bind:value={newRuleAction} class="vp-input font-mono text-xs">
							<option value="move">Move to folder</option>
							<option value="flag">Star / Flag</option>
							<option value="discard">Discard</option>
						</select>
						<div class="flex gap-1.5">
							{#if newRuleAction === 'move'}
								<input type="text" bind:value={newRuleTarget} placeholder="Archive" class="vp-input min-w-0 flex-1 font-mono text-xs" />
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
									<span>
										<strong>{rule.name}</strong>
										<span class="ml-2 font-mono text-[11px]" style="color: var(--text-secondary);">
											if {rule.matchField} contains "{rule.matchValue}" → {rule.action} {rule.target}
										</span>
									</span>
									<button
										type="button"
										class="vp-btn vp-btn-ghost p-1"
										style="color: var(--danger);"
										onclick={() => void handleDeleteSelfSieve(rule.id)}
									>
										<Trash2 size={13} />
									</button>
								</li>
							{/each}
						</ul>
					{/if}
				</div>
			</div>
		{/if}
	</div>

	{#snippet footer()}
		<button type="button" class="vp-btn vp-btn-primary" onclick={() => (settingsOpen = false)}>
			Done
		</button>
	{/snippet}
</Modal>

<!-- Confirm Sign Out Modal -->
<Modal
	open={logoutConfirmOpen}
	title="Sign Out of Webmail?"
	subtitle={signedInMailbox}
	onclose={() => (logoutConfirmOpen = false)}
>
	<p class="text-xs leading-relaxed" style="color: var(--text-secondary);">
		Signing out wipes your mailbox decryption session from RAM immediately. You will need your mailbox
		password to unlock it again.
	</p>
	{#snippet footer()}
		<button type="button" class="vp-btn vp-btn-secondary" onclick={() => (logoutConfirmOpen = false)}>
			Cancel
		</button>
		<button type="button" class="vp-btn vp-btn-danger" onclick={() => void confirmLogout()}>
			<LogOut size={14} />
			Sign Out
		</button>
	{/snippet}
</Modal>
