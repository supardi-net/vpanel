/**
 * Lightweight zero-dependency WebAuthn / Passkey browser bridge for vPanel.
 * Converts between Base64URL JSON (webauthn-rs) and ArrayBuffer (navigator.credentials).
 */

function base64UrlToBuffer(value: string): ArrayBuffer {
	const padded = value.replace(/-/g, '+').replace(/_/g, '/') + '='.repeat((4 - (value.length % 4)) % 4);
	const binary = atob(padded);
	const bytes = new Uint8Array(binary.length);
	for (let i = 0; i < binary.length; i++) {
		bytes[i] = binary.charCodeAt(i);
	}
	return bytes.buffer;
}

function bufferToBase64Url(buffer: ArrayBuffer): string {
	const bytes = new Uint8Array(buffer);
	let binary = '';
	for (let i = 0; i < bytes.byteLength; i++) {
		binary += String.fromCharCode(bytes[i]);
	}
	return btoa(binary).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/g, '');
}

export function isWebAuthnSupported(): boolean {
	return (
		typeof window !== 'undefined' &&
		typeof window.PublicKeyCredential !== 'undefined' &&
		typeof navigator !== 'undefined' &&
		typeof navigator.credentials?.create === 'function' &&
		typeof navigator.credentials?.get === 'function'
	);
}

/**
 * Runs navigator.credentials.create() from a webauthn-rs CreationChallengeResponse
 * and returns a JSON payload matching webauthn-rs RegisterPublicKeyCredential.
 */
export async function createPasskeyCredential(
	optionsJson: Record<string, unknown>
): Promise<Record<string, unknown>> {
	if (!isWebAuthnSupported()) {
		throw new Error('WebAuthn / Passkeys are not supported in this browser or non-HTTPS context.');
	}

	const pub = (optionsJson.publicKey ?? optionsJson) as Record<string, unknown>;
	const user = pub.user as Record<string, unknown>;
	const excludeCredentials: PublicKeyCredentialDescriptor[] | undefined = Array.isArray(
		pub.excludeCredentials
	)
		? pub.excludeCredentials.map((c: Record<string, unknown>) => ({
				...(c as unknown as PublicKeyCredentialDescriptor),
				type: (c.type as PublicKeyCredentialType) ?? 'public-key',
				id: base64UrlToBuffer(String(c.id))
			}))
		: undefined;

	const publicKey: PublicKeyCredentialCreationOptions = {
		...(pub as unknown as PublicKeyCredentialCreationOptions),
		challenge: base64UrlToBuffer(String(pub.challenge)),
		user: {
			...(user as unknown as PublicKeyCredentialUserEntity),
			id: base64UrlToBuffer(String(user.id))
		},
		excludeCredentials
	};

	const cred = (await navigator.credentials.create({ publicKey })) as PublicKeyCredential | null;
	if (!cred) {
		throw new Error('Passkey registration was cancelled.');
	}

	const response = cred.response as AuthenticatorAttestationResponse;
	const transports =
		typeof response.getTransports === 'function' ? response.getTransports() : undefined;

	return {
		id: cred.id,
		rawId: bufferToBase64Url(cred.rawId),
		type: cred.type,
		response: {
			attestationObject: bufferToBase64Url(response.attestationObject),
			clientDataJSON: bufferToBase64Url(response.clientDataJSON),
			...(transports ? { transports } : {})
		},
		extensions: cred.getClientExtensionResults?.() ?? {}
	};
}

/**
 * Runs navigator.credentials.get() from a webauthn-rs RequestChallengeResponse
 * and returns a JSON payload matching webauthn-rs PublicKeyCredential.
 */
export async function getPasskeyAssertion(
	optionsJson: Record<string, unknown>
): Promise<Record<string, unknown>> {
	if (!isWebAuthnSupported()) {
		throw new Error('WebAuthn / Passkeys are not supported in this browser or non-HTTPS context.');
	}

	const pub = (optionsJson.publicKey ?? optionsJson) as Record<string, unknown>;
	const allowCredentials: PublicKeyCredentialDescriptor[] | undefined = Array.isArray(
		pub.allowCredentials
	)
		? pub.allowCredentials.map((c: Record<string, unknown>) => ({
				...(c as unknown as PublicKeyCredentialDescriptor),
				type: (c.type as PublicKeyCredentialType) ?? 'public-key',
				id: base64UrlToBuffer(String(c.id))
			}))
		: undefined;

	const publicKey: PublicKeyCredentialRequestOptions = {
		...(pub as unknown as PublicKeyCredentialRequestOptions),
		challenge: base64UrlToBuffer(String(pub.challenge)),
		allowCredentials
	};

	const cred = (await navigator.credentials.get({ publicKey })) as PublicKeyCredential | null;
	if (!cred) {
		throw new Error('Passkey sign-in was cancelled.');
	}

	const response = cred.response as AuthenticatorAssertionResponse;
	return {
		id: cred.id,
		rawId: bufferToBase64Url(cred.rawId),
		type: cred.type,
		response: {
			authenticatorData: bufferToBase64Url(response.authenticatorData),
			clientDataJSON: bufferToBase64Url(response.clientDataJSON),
			signature: bufferToBase64Url(response.signature),
			userHandle: response.userHandle ? bufferToBase64Url(response.userHandle) : null
		},
		extensions: cred.getClientExtensionResults?.() ?? {}
	};
}
