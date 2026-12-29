<script lang="ts">
	import { untrack } from 'svelte';
	import { page } from '$app/state';
	import {
		deleteLiveWebmailMessage,
		fetchLiveWebmailMessage,
		fetchLiveWebmailMessages,
		markLiveWebmailRead,
		sendLiveWebmailMessage,
		webmailAttachmentDownloadUrl,
		type WebmailFolder,
		type WebmailFolderCounts,
		type WebmailMessageDetail,
		type WebmailMessageSummary
	} from '#lib/api/client';
	import Badge from '#lib/components/ui/Badge.svelte';
	import Modal from '#lib/components/ui/Modal.svelte';
	import { confirmStore } from '#lib/stores/confirm.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { toastStore } from '#lib/stores/toast.svelte';
	import {
		Code2,
		Download,
		Inbox,
		Mail,
		MailOpen,
		Paperclip,
		PenSquare,
		Plus,
		RefreshCw,
		Reply,
		Search,
		Send,
		ShieldCheck,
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
		// Strict DOMParser allowlist fallback when native Sanitizer API is unavailable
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

	const activeMailboxes = $derived(
		panelStore.mail.mailboxes.filter((m) => m.status === 'active')
	);

	let selectedMailbox = $state('');
	let activeFolder = $state<WebmailFolder>('inbox');
	let searchQuery = $state('');
	let loadingList = $state(false);
	let loadingMessage = $state(false);
	let sending = $state(false);

	let counts = $state<WebmailFolderCounts>({ inbox: 0, inboxUnread: 0, sent: 0, trash: 0 });
	let messages = $state<WebmailMessageSummary[]>([]);
	let selectedId = $state<string | null>(null);
	let activeDetail = $state<WebmailMessageDetail | null>(null);
	let showRawHeaders = $state(false);
	let renderHtmlMode = $state(false);
	let htmlContainer = $state<HTMLDivElement | null>(null);

	// Compose / Reply Modal state
	let composeOpen = $state(false);
	let composeTo = $state('');
	let composeCc = $state('');
	let composeSubject = $state('');
	let composeBody = $state('');
	let composeInReplyTo = $state<string | undefined>(undefined);
	let composeAttachments = $state<{ filename: string; contentType: string; sizeBytes: number; dataBase64: string }[]>([]);
	let composeError = $state('');
	let toTouched = $state(false);
	let subjectTouched = $state(false);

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

	// Mock-mode store (so Playwright E2E and mock previews work fully offline)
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
					textBody: `Hello,\n\nYour mailbox ${mailbox} is active on Postfix + Dovecot with OpenDKIM RSA-2048 signing and Anti-PBL header privacy.\n\nYou can send and receive real emails directly from this Webmail interface or any IMAP/SMTP client.\n\n— vPanel Mail Server`,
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
						{ name: 'Received', value: 'from [127.0.0.1] (localhost [127.0.0.1]) by mail.vpanel.test' }
					],
					rawHeaders: `From: postmaster@${domain}\nTo: ${mailbox}\nSubject: Welcome to vPanel Built-in Webmail (DKIM Ready)\nDKIM-Signature: ${sig}\nReceived: from [127.0.0.1] (localhost [127.0.0.1]) by mail.vpanel.test`,
					sizeBytes: 612
				}
			];
		}
		return mockMessages[mailbox];
	}

	function computeMockCounts(mailbox: string): WebmailFolderCounts {
		const list = ensureMockSeed(mailbox);
		const inboxItems = list.filter((m) => m.folder === 'inbox');
		return {
			inbox: inboxItems.length,
			inboxUnread: inboxItems.filter((m) => m.unread).length,
			sent: list.filter((m) => m.folder === 'sent').length,
			trash: list.filter((m) => m.folder === 'trash').length
		};
	}

	function toSummary(m: WebmailMessageDetail): WebmailMessageSummary {
		return {
			id: m.id,
			folder: m.folder,
			from: m.from,
			to: m.to,
			cc: m.cc,
			subject: m.subject,
			date: m.date,
			timestamp: m.timestamp,
			snippet: m.textBody.replace(/\s+/g, ' ').trim().slice(0, 140),
			unread: m.unread,
			hasDkim: m.hasDkim,
			dkimDomain: m.dkimDomain,
			dkimSelector: m.dkimSelector,
			sizeBytes: m.sizeBytes
		};
	}

	// Sync initial mailbox selection from query param `?mailbox=` or first active mailbox
	$effect(() => {
		const queryMb = page.url.searchParams.get('mailbox')?.trim().toLowerCase() ?? '';
		const list = activeMailboxes;
		if (list.length === 0) {
			selectedMailbox = '';
			return;
		}
		if (queryMb && list.some((m) => m.address.toLowerCase() === queryMb)) {
			if (selectedMailbox !== queryMb) {
				selectedMailbox = queryMb;
			}
			return;
		}
		if (!selectedMailbox || !list.some((m) => m.address === selectedMailbox)) {
			selectedMailbox = list[0].address;
		}
	});

	let lastLoadKey = '';

	async function loadMessages(keepSelection = false) {
		if (!selectedMailbox) {
			messages = [];
			activeDetail = null;
			selectedId = null;
			counts = { inbox: 0, inboxUnread: 0, sent: 0, trash: 0 };
			return;
		}

		if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null) {
			loadingList = true;
			const res = await fetchLiveWebmailMessages(
				panelStore.liveApiBase,
				selectedMailbox,
				activeFolder,
				searchQuery,
				untrack(() => panelStore.liveNodeId())
			);
			loadingList = false;
			if (res.ok) {
				counts = res.counts ?? counts;
				messages = res.messages ?? [];
				if (!keepSelection || !messages.some((m) => m.id === selectedId)) {
					selectedId = null;
					activeDetail = null;
				}
			} else if (res.message) {
				toastStore.push('Failed to load mailbox', { description: res.message, tone: 'danger' });
			}
			return;
		}

		// Mock mode
		const all = ensureMockSeed(selectedMailbox);
		counts = computeMockCounts(selectedMailbox);
		const q = searchQuery.trim().toLowerCase();
		messages = all
			.filter((m) => m.folder === activeFolder)
			.filter((m) => {
				if (!q) return true;
				return `${m.from} ${m.to} ${m.subject} ${m.textBody}`.toLowerCase().includes(q);
			})
			.sort((a, b) => b.timestamp - a.timestamp)
			.map(toSummary);
		if (!keepSelection || !messages.some((m) => m.id === selectedId)) {
			selectedId = null;
			activeDetail = null;
		}
	}

	$effect(() => {
		const mode = panelStore.backendMode;
		const srv = panelStore.activeServerId;
		const mb = selectedMailbox;
		const folder = activeFolder;
		const q = searchQuery;
		const key = `${mode}::${srv}::${mb}::${folder}::${q}`;
		if (key !== lastLoadKey) {
			lastLoadKey = key;
			untrack(() => {
				void loadMessages(false);
			});
		}
	});

	$effect(() => {
		if (renderHtmlMode && htmlContainer && activeDetail?.htmlBody) {
			renderSafeHtml(htmlContainer, activeDetail.htmlBody);
		}
	});

	async function openMessage(id: string) {
		selectedId = id;
		showRawHeaders = false;
		renderHtmlMode = false;

		if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null) {
			loadingMessage = true;
			const res = await fetchLiveWebmailMessage(
				panelStore.liveApiBase,
				id,
				selectedMailbox,
				activeFolder,
				untrack(() => panelStore.liveNodeId())
			);
			loadingMessage = false;
			if (res.ok && res.message) {
				activeDetail = res.message;
				if (res.counts) counts = res.counts;
				messages = messages.map((m) => (m.id === id ? { ...m, unread: false } : m));
			} else if (res.error) {
				toastStore.push('Could not open email', { description: res.error, tone: 'danger' });
			}
			return;
		}

		// Mock mode
		const list = ensureMockSeed(selectedMailbox);
		const found = list.find((m) => m.id === id && m.folder === activeFolder);
		if (found) {
			found.unread = false;
			activeDetail = { ...found };
			counts = computeMockCounts(selectedMailbox);
			messages = messages.map((m) => (m.id === id ? { ...m, unread: false } : m));
		}
	}

	async function toggleReadState(msg: WebmailMessageDetail) {
		const nextUnread = !msg.unread;
		if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null) {
			const res = await markLiveWebmailRead(
				panelStore.liveApiBase,
				msg.id,
				selectedMailbox,
				activeFolder,
				nextUnread,
				untrack(() => panelStore.liveNodeId())
			);
			if (res.ok) {
				if (res.counts) counts = res.counts;
				activeDetail = { ...msg, unread: nextUnread };
				messages = messages.map((m) => (m.id === msg.id ? { ...m, unread: nextUnread } : m));
			}
			return;
		}
		const found = ensureMockSeed(selectedMailbox).find((m) => m.id === msg.id);
		if (found) {
			found.unread = nextUnread;
			activeDetail = { ...found };
			counts = computeMockCounts(selectedMailbox);
			messages = messages.map((m) => (m.id === msg.id ? { ...m, unread: nextUnread } : m));
		}
	}

	async function handleDeleteMessage(msg: WebmailMessageDetail) {
		if (activeFolder === 'trash') {
			const ok = await confirmStore.ask({
				title: 'Permanently Delete Email?',
				description: 'This message will be permanently erased from Maildir storage on disk.',
				target: msg.subject,
				consequence: 'Deleted messages cannot be recovered from Trash.',
				confirmLabel: 'Delete Forever',
				mode: 'click'
			});
			if (!ok) return;
		}

		if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null) {
			const res = await deleteLiveWebmailMessage(
				panelStore.liveApiBase,
				msg.id,
				selectedMailbox,
				activeFolder,
				untrack(() => panelStore.liveNodeId())
			);
			if (res.ok) {
				if (res.counts) counts = res.counts;
				toastStore.push(res.message, { tone: 'info' });
				selectedId = null;
				activeDetail = null;
				await loadMessages(false);
			} else {
				toastStore.push('Delete failed', { description: res.message, tone: 'danger' });
			}
			return;
		}

		// Mock mode
		const list = ensureMockSeed(selectedMailbox);
		if (activeFolder === 'trash') {
			mockMessages[selectedMailbox] = list.filter((m) => m.id !== msg.id);
		} else {
			const target = list.find((m) => m.id === msg.id);
			if (target) target.folder = 'trash';
		}
		selectedId = null;
		activeDetail = null;
		await loadMessages(false);
		toastStore.push(activeFolder === 'trash' ? 'Message permanently deleted' : 'Moved to Trash', {
			tone: 'info'
		});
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
			composeBody = `\n\n--- On ${replyTo.date}, ${replyTo.from} wrote ---\n${replyTo.textBody
				.split('\n')
				.map((l) => `> ${l}`)
				.join('\n')}`;
			composeInReplyTo = replyTo.messageId || undefined;
		} else {
			composeTo = '';
			composeCc = '';
			composeSubject = '';
			composeBody = '';
			composeInReplyTo = undefined;
		}
		composeOpen = true;
	}

	const toFieldInvalid = $derived(
		toTouched && !/^[^\s@]+@[^\s@]+\.[^\s@]+(\s*[,;]\s*[^\s@]+@[^\s@]+\.[^\s@]+)*$/.test(composeTo.trim())
	);
	const subjectFieldInvalid = $derived(subjectTouched && composeSubject.trim().length === 0);

	async function handleSendEmail(e: SubmitEvent) {
		e.preventDefault();
		toTouched = true;
		subjectTouched = true;
		composeError = '';

		if (!selectedMailbox) return;
		if (!composeTo.trim() || toFieldInvalid) {
			composeError = 'Enter at least one valid recipient address (e.g. user@tokobagus.test).';
			return;
		}
		if (!composeSubject.trim()) {
			composeError = 'Subject is required.';
			return;
		}

		if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null) {
			sending = true;
			const res = await sendLiveWebmailMessage(
				panelStore.liveApiBase,
				{
					from: selectedMailbox,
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
				},
				untrack(() => panelStore.liveNodeId())
			);
			sending = false;
			if (!res.ok) {
				composeError = res.message;
				return;
			}
			if (res.counts) counts = res.counts;
			composeOpen = false;
			toastStore.push('Email sent', { description: res.message, tone: 'ok' });
			// Brief pause lets Postfix -> OpenDKIM -> Dovecot LMTP deliver local self-tests before refresh
			setTimeout(() => {
				void loadMessages(true);
			}, 450);
			return;
		}

		// Mock mode: deliver to local recipient's mock inbox AND sender's Sent folder
		const now = Math.floor(Date.now() / 1000);
		const domain = selectedMailbox.split('@')[1] ?? 'vpanel.dev';
		const sig = `v=1; a=rsa-sha256; c=relaxed/relaxed; d=${domain}; s=vpanel2026; h=Date:From:To:Subject; bh=mock==; b=mock==`;
		const sentMsg: WebmailMessageDetail = {
			id: `mock-${Date.now()}`,
			folder: 'sent',
			from: selectedMailbox,
			to: composeTo.trim(),
			cc: composeCc.trim(),
			subject: composeSubject.trim(),
			date: 'Just now',
			timestamp: now,
			messageId: `<${Date.now()}@${domain}>`,
			textBody: composeBody,
			htmlBody: null,
			unread: false,
			hasDkim: true,
			dkimSignature: sig,
			dkimDomain: domain,
			dkimSelector: 'vpanel2026',
			headers: [
				{ name: 'From', value: selectedMailbox },
				{ name: 'To', value: composeTo.trim() },
				{ name: 'Subject', value: composeSubject.trim() },
				{ name: 'DKIM-Signature', value: sig }
			],
			rawHeaders: `From: ${selectedMailbox}\nTo: ${composeTo.trim()}\nSubject: ${composeSubject.trim()}\nDKIM-Signature: ${sig}`,
			attachments: composeAttachments.map((a, index) => ({
				index,
				filename: a.filename,
				contentType: a.contentType,
				sizeBytes: a.sizeBytes
			})),
			sizeBytes: composeBody.length + 200
		};
		ensureMockSeed(selectedMailbox).unshift(sentMsg);
		const rcpt = composeTo.trim().toLowerCase();
		if (activeMailboxes.some((m) => m.address.toLowerCase() === rcpt)) {
			ensureMockSeed(rcpt).unshift({
				...sentMsg,
				id: `mock-rx-${Date.now()}`,
				folder: 'inbox',
				unread: true
			});
		}
		composeOpen = false;
		await loadMessages(true);
		toastStore.push('Email sent', {
			description: `Delivered from ${selectedMailbox} to ${composeTo.trim()}`,
			tone: 'ok'
		});
	}

	const otherMailboxes = $derived(
		activeMailboxes.filter((m) => m.address !== selectedMailbox)
	);
</script>

<div class="space-y-4">
	{#if activeMailboxes.length === 0}
		<div class="vp-card flex flex-col items-center justify-center p-12 text-center">
			<div
				class="flex size-12 items-center justify-center rounded-xl"
				style="background: var(--accent-soft); color: var(--accent);"
			>
				<Mail size={22} />
			</div>
			<h3 class="mt-3 text-sm font-semibold">No active mailboxes yet</h3>
			<p class="mt-1 max-w-md text-xs" style="color: var(--text-secondary);">
				Create at least one mailbox inside a Mail Domain to open the built-in vPanel Webmail client
				with live Postfix + Dovecot + OpenDKIM delivery.
			</p>
			<a href="/plugins/mail-suite" class="vp-btn vp-btn-primary mt-4">
				<Plus size={14} />
				Go to Mail Domains
			</a>
		</div>
	{:else}
		<!-- Top Webmail Controls Bar -->
		<section class="vp-card p-3.5">
			<div class="flex flex-col gap-3 lg:flex-row lg:items-center lg:justify-between">
				<div class="flex flex-wrap items-center gap-2.5">
					<label class="flex items-center gap-2 text-xs">
						<span class="font-medium" style="color: var(--text-secondary);">Mailbox</span>
						<select
							aria-label="Active Webmail mailbox"
							bind:value={selectedMailbox}
							class="vp-input py-1.5 font-mono text-xs"
						>
							{#each activeMailboxes as mb (mb.id)}
								<option value={mb.address}>{mb.address}</option>
							{/each}
						</select>
					</label>

					<!-- Folder Switcher Tabs -->
					<div
						role="tablist"
						aria-label="Webmail folders"
						class="inline-flex rounded-lg border p-0.5 text-xs"
						style="background: var(--bg-surface-subtle); border-color: var(--border-subtle);"
					>
						{#each [
							{ id: 'inbox' as const, label: 'Inbox', icon: Inbox, count: counts.inbox, unread: counts.inboxUnread },
							{ id: 'sent' as const, label: 'Sent', icon: Send, count: counts.sent, unread: 0 },
							{ id: 'trash' as const, label: 'Trash', icon: Trash2, count: counts.trash, unread: 0 }
						] as tab (tab.id)}
							<button
								type="button"
								role="tab"
								aria-selected={activeFolder === tab.id}
								onclick={() => (activeFolder = tab.id)}
								class="inline-flex items-center gap-1.5 rounded-md px-2.5 py-1 font-medium transition-colors"
								style={activeFolder === tab.id
									? 'background: var(--bg-surface); color: var(--text-primary); box-shadow: var(--shadow-sm);'
									: 'color: var(--text-secondary);'}
							>
								<tab.icon size={13} />
								<span>{tab.label}</span>
								{#if tab.unread > 0}
									<span
										class="rounded-full px-1.5 py-0.2 font-mono text-[10px] font-semibold"
										style="background: var(--accent-soft); color: var(--accent);"
									>
										{tab.unread}
									</span>
								{:else if tab.count > 0}
									<span class="font-mono text-[10px]" style="color: var(--text-muted);">
										{tab.count}
									</span>
								{/if}
							</button>
						{/each}
					</div>
				</div>

				<div class="flex flex-wrap items-center gap-2">
					<div class="relative flex-1 sm:w-52 sm:flex-none">
						<Search
							size={13}
							class="pointer-events-none absolute top-1/2 left-2.5 -translate-y-1/2"
							style="color: var(--text-muted);"
						/>
						<input
							type="search"
							aria-label="Search messages"
							bind:value={searchQuery}
							placeholder="Search mail..."
							class="vp-input w-full py-1.5 pl-8 text-xs"
						/>
					</div>
					<button
						type="button"
						class="vp-btn vp-btn-secondary py-1.5 text-xs"
						disabled={loadingList}
						onclick={() => void loadMessages(true)}
					>
						<RefreshCw size={13} class={loadingList ? 'animate-spin' : ''} />
						Refresh
					</button>
					<button
						type="button"
						class="vp-btn vp-btn-primary py-1.5 text-xs"
						onclick={() => openCompose()}
					>
						<PenSquare size={13} />
						Compose
					</button>
				</div>
			</div>
		</section>

		<!-- 2-Pane Split Inbox & Reader -->
		<div class="grid gap-4 lg:grid-cols-12">
			<!-- Left Pane: Message List -->
			<section
				aria-label="Message list"
				class="vp-card flex min-h-[26rem] flex-col overflow-hidden lg:col-span-5"
			>
				<div
					class="flex items-center justify-between border-b px-3.5 py-2.5 text-xs"
					style="border-color: var(--border-subtle); background: var(--bg-surface-subtle);"
				>
					<span class="font-semibold capitalize">{activeFolder}</span>
					<span class="font-mono text-[11px]" style="color: var(--text-muted);">
						{messages.length} {messages.length === 1 ? 'message' : 'messages'}
					</span>
				</div>

				{#if loadingList && messages.length === 0}
					<div class="space-y-2.5 p-3.5" aria-busy="true">
						{#each [1, 2, 3] as row (row)}
							<div class="vp-skeleton h-14 w-full rounded-lg"></div>
						{/each}
					</div>
				{:else if messages.length === 0}
					<div class="flex flex-1 flex-col items-center justify-center p-8 text-center">
						<MailOpen size={24} style="color: var(--text-muted);" />
						<p class="mt-2 text-xs font-medium">No messages in {activeFolder}</p>
						<p class="mt-1 text-[11px]" style="color: var(--text-secondary);">
							{#if activeFolder === 'inbox'}
								Click <strong>Compose</strong> to send a test email via Postfix + OpenDKIM.
							{:else}
								Messages in this folder will appear here automatically.
							{/if}
						</p>
					</div>
				{:else}
					<ul class="divide-y overflow-y-auto" style="border-color: var(--border-subtle);">
						{#each messages as msg (msg.id)}
							<li>
								<button
									type="button"
									onclick={() => void openMessage(msg.id)}
									class="w-full px-3.5 py-3 text-left transition-colors hover:opacity-95"
									style={selectedId === msg.id
										? 'background: var(--accent-soft);'
										: msg.unread
											? 'background: var(--bg-surface);'
											: 'background: transparent;'}
								>
									<div class="flex items-center justify-between gap-2">
										<div class="flex min-w-0 items-center gap-1.5">
											{#if msg.unread}
												<span
													class="size-2 shrink-0 rounded-full"
													style="background: var(--accent);"
													aria-label="Unread"
												></span>
											{/if}
											<span
												class="truncate font-mono text-xs {msg.unread ? 'font-semibold' : 'font-medium'}"
											>
												{activeFolder === 'sent' ? `To: ${msg.to}` : msg.from || '(Unknown sender)'}
											</span>
										</div>
										<span class="shrink-0 font-mono text-[10px]" style="color: var(--text-muted);">
											{msg.date.replace(' UTC', '')}
										</span>
									</div>
									<div class="mt-1 flex items-center justify-between gap-2">
										<p class="truncate text-xs {msg.unread ? 'font-semibold' : ''}">
											{msg.subject}
										</p>
										<div class="flex shrink-0 items-center gap-1">
											{#if (msg.attachmentCount ?? 0) > 0}
												<span
													class="inline-flex items-center gap-0.5 rounded px-1 py-0.5 font-mono text-[9px]"
													style="background: var(--bg-surface-subtle); color: var(--text-secondary);"
													title="{msg.attachmentCount} attachment(s)"
												>
													<Paperclip size={9} />
													{msg.attachmentCount}
												</span>
											{/if}
											{#if msg.hasDkim}
												<span
													class="rounded px-1 py-0.5 font-mono text-[9px] font-semibold"
													style="background: var(--ok-soft); color: var(--ok);"
												>
													DKIM
												</span>
											{/if}
										</div>
									</div>
									<p class="mt-0.5 line-clamp-1 text-[11px]" style="color: var(--text-secondary);">
										{msg.snippet || '(Empty message)'}
									</p>
								</button>
							</li>
						{/each}
					</ul>
				{/if}
			</section>

			<!-- Right Pane: Message Reader -->
			<section
				aria-label="Message reader"
				class="vp-card flex min-h-[26rem] flex-col overflow-hidden lg:col-span-7"
			>
				{#if loadingMessage}
					<div class="space-y-3 p-5" aria-busy="true">
						<div class="vp-skeleton h-6 w-2/3 rounded"></div>
						<div class="vp-skeleton h-4 w-1/2 rounded"></div>
						<div class="vp-skeleton h-32 w-full rounded"></div>
					</div>
				{:else if !activeDetail}
					<div class="flex flex-1 flex-col items-center justify-center p-10 text-center">
						<div
							class="flex size-11 items-center justify-center rounded-xl"
							style="background: var(--bg-surface-subtle); color: var(--text-muted);"
						>
							<Mail size={20} />
						</div>
						<p class="mt-3 text-xs font-medium">Select an email to read</p>
						<p class="mt-1 max-w-xs text-[11px]" style="color: var(--text-secondary);">
							Emails are read directly from Dovecot Maildir storage and stay 100% synced with IMAP
							clients.
						</p>
					</div>
				{:else}
					<!-- Reader Header -->
					<div class="space-y-3 border-b p-4" style="border-color: var(--border-subtle);">
						<div class="flex flex-wrap items-start justify-between gap-2">
							<h3 class="text-sm font-semibold leading-snug">{activeDetail.subject}</h3>
							<div class="flex flex-wrap items-center gap-1.5">
								<button
									type="button"
									class="vp-btn vp-btn-secondary px-2.5 py-1 text-xs"
									onclick={() => activeDetail && openCompose(activeDetail)}
								>
									<Reply size={13} />
									Reply
								</button>
								<button
									type="button"
									class="vp-btn vp-btn-ghost px-2 py-1 text-xs"
									onclick={() => activeDetail && void toggleReadState(activeDetail)}
								>
									<MailOpen size={13} />
									{activeDetail.unread ? 'Mark Read' : 'Mark Unread'}
								</button>
								<button
									type="button"
									class="vp-btn vp-btn-ghost px-2 py-1 text-xs"
									onclick={() => (showRawHeaders = !showRawHeaders)}
								>
									<Code2 size={13} />
									{showRawHeaders ? 'Hide Headers' : 'Headers'}
								</button>
								<button
									type="button"
									class="vp-btn vp-btn-ghost p-1.5 text-xs"
									style="color: var(--danger);"
									aria-label={activeFolder === 'trash' ? 'Delete permanently' : 'Move to Trash'}
									onclick={() => activeDetail && void handleDeleteMessage(activeDetail)}
								>
									<Trash2 size={14} />
								</button>
							</div>
						</div>

						<div class="space-y-1 text-xs" style="color: var(--text-secondary);">
							<p>
								<span class="font-medium" style="color: var(--text-muted);">From:</span>
								<span class="font-mono" style="color: var(--text-primary);">{activeDetail.from}</span>
							</p>
							<p>
								<span class="font-medium" style="color: var(--text-muted);">To:</span>
								<span class="font-mono">{activeDetail.to}</span>
							</p>
							{#if activeDetail.cc}
								<p>
									<span class="font-medium" style="color: var(--text-muted);">Cc:</span>
									<span class="font-mono">{activeDetail.cc}</span>
								</p>
							{/if}
							<div class="flex flex-wrap items-center gap-2 pt-1">
								<span class="font-mono text-[11px]" style="color: var(--text-muted);">
									{activeDetail.date} · {(activeDetail.sizeBytes / 1024).toFixed(1)} KB
								</span>
								{#if activeDetail.hasDkim}
									<Badge tone="ok" dot>
										<ShieldCheck size={11} />
										DKIM Signed {activeDetail.dkimDomain ? `(${activeDetail.dkimDomain})` : ''}
									</Badge>
								{:else}
									<Badge tone="neutral">No DKIM Header</Badge>
								{/if}
								{#if activeDetail.htmlBody}
									<button
										type="button"
										class="rounded border px-2 py-0.5 text-[11px] font-medium"
										style="border-color: var(--border-subtle); color: var(--accent);"
										onclick={() => (renderHtmlMode = !renderHtmlMode)}
									>
										{renderHtmlMode ? 'View Plain Text' : 'Render Sanitized HTML'}
									</button>
								{/if}
							</div>
						</div>

						{#if showRawHeaders}
							<div
								class="max-h-48 overflow-auto rounded-lg border p-3 font-mono text-[11px] whitespace-pre-wrap break-all"
								style="background: var(--bg-surface-subtle); border-color: var(--border-subtle); color: var(--text-secondary);"
							>
								{activeDetail.rawHeaders}
							</div>
						{/if}
					</div>

					<!-- Message Body -->
					<div class="flex-1 overflow-y-auto p-5 text-xs leading-relaxed space-y-4">
						{#if renderHtmlMode && activeDetail.htmlBody}
							<div bind:this={htmlContainer} class="prose-sm max-w-none space-y-2"></div>
						{:else}
							<div class="whitespace-pre-wrap break-words font-sans text-[13px]">
								{activeDetail.textBody}
							</div>
						{/if}

						{#if activeDetail.attachments && activeDetail.attachments.length > 0}
							<div class="border-t pt-4 space-y-2" style="border-color: var(--border-subtle);">
								<p class="flex items-center gap-1.5 text-xs font-semibold">
									<Paperclip size={13} />
									Attachments ({activeDetail.attachments.length})
								</p>
								<div class="flex flex-wrap gap-2">
									{#each activeDetail.attachments as att (att.index)}
										{#if panelStore.backendMode === 'live' && panelStore.liveApiBase !== null}
											<a
												href={webmailAttachmentDownloadUrl(
													panelStore.liveApiBase,
													activeDetail.id,
													att.index,
													selectedMailbox,
													activeFolder,
													panelStore.liveNodeId()
												)}
												download={att.filename}
												class="vp-btn vp-btn-secondary px-2.5 py-1.5 text-xs"
											>
												<Download size={12} />
												<span class="font-mono">{att.filename}</span>
												<span style="color: var(--text-muted);">
													({(att.sizeBytes / 1024).toFixed(1)} KB)
												</span>
											</a>
										{:else}
											<span
												class="inline-flex items-center gap-1.5 rounded-lg border px-2.5 py-1.5 font-mono text-xs"
												style="border-color: var(--border-subtle); background: var(--bg-surface-subtle);"
											>
												<Paperclip size={12} />
												{att.filename} ({(att.sizeBytes / 1024).toFixed(1)} KB)
											</span>
										{/if}
									{/each}
								</div>
							</div>
						{/if}
					</div>
				{/if}
			</section>
		</div>
	{/if}
</div>

<!-- Compose / Reply Email Modal -->
<Modal
	open={composeOpen}
	title={composeInReplyTo ? 'Reply Email' : 'Compose Email'}
	subtitle="Delivered via live Postfix SMTP (:587) with automatic OpenDKIM RSA-2048 signing."
	onclose={() => (composeOpen = false)}
>
	<form id="webmail-compose-form" onsubmit={handleSendEmail} class="space-y-3.5" novalidate>
		<div class="vp-card-subtle flex items-center justify-between px-3 py-2 text-xs">
			<span style="color: var(--text-secondary);">From</span>
			<span class="font-mono font-semibold">{selectedMailbox}</span>
		</div>

		<div class="space-y-1 text-xs">
			<label for="webmail-to" class="block font-medium">To</label>
			<span id="webmail-to-hint" class="block text-[11px]" style="color: var(--text-muted);">
				Format: recipient@domain.test (separate multiple recipients with commas)
			</span>
			<!-- svelte-ignore a11y_autofocus -->
			<input
				id="webmail-to"
				type="text"
				required
				autofocus
				autocomplete="email"
				bind:value={composeTo}
				onblur={() => (toTouched = true)}
				aria-invalid={toFieldInvalid ? 'true' : 'false'}
				aria-describedby={toFieldInvalid ? 'webmail-to-hint webmail-to-error' : 'webmail-to-hint'}
				placeholder="admin@tokobagus.test"
				class="vp-input w-full font-mono"
			/>
			{#if toFieldInvalid}
				<p id="webmail-to-error" class="text-[11px]" style="color: var(--danger);">
					Error: Enter a valid email address in the format user@domain.tld.
				</p>
			{/if}

			{#if otherMailboxes.length > 0}
				<div class="flex flex-wrap items-center gap-1.5 pt-1">
					<span class="text-[11px]" style="color: var(--text-muted);">Quick pick local:</span>
					{#each otherMailboxes.slice(0, 6) as mb (mb.id)}
						<button
							type="button"
							class="rounded-full border px-2 py-0.5 font-mono text-[10px] transition-colors"
							style="border-color: var(--border-subtle); background: var(--bg-surface-subtle); color: var(--text-secondary);"
							onclick={() => {
								composeTo = mb.address;
								toTouched = false;
							}}
						>
							{mb.address}
						</button>
					{/each}
				</div>
			{/if}
		</div>

		<div class="space-y-1 text-xs">
			<label for="webmail-cc" class="block font-medium">
				Cc <span class="font-normal" style="color: var(--text-muted);">(optional)</span>
			</label>
			<input
				id="webmail-cc"
				type="text"
				bind:value={composeCc}
				placeholder="copy@tokobagus.test"
				class="vp-input w-full font-mono"
			/>
		</div>

		<div class="space-y-1 text-xs">
			<label for="webmail-subject" class="block font-medium">Subject</label>
			<input
				id="webmail-subject"
				type="text"
				required
				bind:value={composeSubject}
				onblur={() => (subjectTouched = true)}
				aria-invalid={subjectFieldInvalid ? 'true' : 'false'}
				aria-describedby={subjectFieldInvalid ? 'webmail-subject-error' : undefined}
				placeholder="Hello from vPanel Mail Server"
				class="vp-input w-full"
			/>
			{#if subjectFieldInvalid}
				<p id="webmail-subject-error" class="text-[11px]" style="color: var(--danger);">
					Error: Please enter a subject line.
				</p>
			{/if}
		</div>

		<div class="space-y-1 text-xs">
			<label for="webmail-body" class="block font-medium">Message</label>
			<textarea
				id="webmail-body"
				rows="7"
				bind:value={composeBody}
				placeholder="Write your message here..."
				class="vp-input w-full font-sans text-xs"
			></textarea>
		</div>

		<div class="space-y-2 text-xs">
			<div class="flex items-center justify-between">
				<label for="webmail-attachments" class="inline-flex items-center gap-1.5 font-medium">
					<Paperclip size={12} />
					Attachments <span class="font-normal" style="color: var(--text-muted);">(max 5 files · 5 MB each)</span>
				</label>
				<label
					for="webmail-attachments"
					class="vp-btn vp-btn-secondary cursor-pointer px-2.5 py-1 text-xs"
				>
					<Plus size={12} />
					Attach File
				</label>
				<input
					id="webmail-attachments"
					type="file"
					multiple
					class="sr-only"
					onchange={handleAttachmentFiles}
				/>
			</div>
			{#if composeAttachments.length > 0}
				<div class="flex flex-wrap gap-1.5">
					{#each composeAttachments as att, idx (idx)}
						<span
							class="inline-flex items-center gap-1.5 rounded-full border px-2.5 py-1 font-mono text-[11px]"
							style="border-color: var(--border-subtle); background: var(--bg-surface-subtle);"
						>
							<Paperclip size={10} />
							<span>{att.filename}</span>
							<span style="color: var(--text-muted);">({(att.sizeBytes / 1024).toFixed(1)} KB)</span>
							<button
								type="button"
								aria-label="Remove {att.filename}"
								onclick={() => (composeAttachments = composeAttachments.filter((_, i) => i !== idx))}
							>
								<X size={11} />
							</button>
						</span>
					{/each}
				</div>
			{/if}
		</div>

		{#if composeError}
			<p
				role="alert"
				class="rounded-lg border px-3 py-2 text-xs"
				style="background: var(--danger-soft); border-color: color-mix(in srgb, var(--danger) 30%, transparent); color: var(--danger);"
			>
				{composeError}
			</p>
		{/if}
	</form>

	{#snippet footer()}
		<button type="button" class="vp-btn vp-btn-secondary" onclick={() => (composeOpen = false)}>
			Cancel
		</button>
		<button
			type="submit"
			form="webmail-compose-form"
			class="vp-btn vp-btn-primary"
			disabled={sending}
		>
			<Send size={13} />
			{sending ? 'Sending…' : 'Send Email'}
		</button>
	{/snippet}
</Modal>
