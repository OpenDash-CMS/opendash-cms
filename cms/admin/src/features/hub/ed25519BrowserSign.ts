import type { UpdatesIndexSignatureV1 } from '../../api/hub.ts';

const ED25519_SIGNING_DOMAIN = 'opendash-updates-v1\0';
const OID_ED25519 = new Uint8Array([0x2b, 0x65, 0x70]);
const PKCS8_V1_PREFIX = new Uint8Array([
  0x30, 0x2e, 0x02, 0x01, 0x00, 0x30, 0x05, 0x06,
  0x03, 0x2b, 0x65, 0x70, 0x04, 0x22, 0x04, 0x20,
]);

interface DerTlv {
  tag: number;
  headerLen: number;
  content: Uint8Array;
  nextOffset: number;
}

function readDerTlv(bytes: Uint8Array, offset: number): DerTlv {
  if (offset >= bytes.length) {
    throw new Error('Unexpected end of ASN.1 DER data.');
  }
  const tag = bytes[offset];
  let cursor = offset + 1;
  if (cursor >= bytes.length) {
    throw new Error('Truncated ASN.1 DER length.');
  }
  const firstLen = bytes[cursor++];
  let length = 0;
  if ((firstLen & 0x80) === 0) {
    length = firstLen;
  } else {
    const octets = firstLen & 0x7f;
    if (octets === 0 || octets > 4 || cursor + octets > bytes.length) {
      throw new Error('Unsupported or truncated ASN.1 DER length.');
    }
    for (let i = 0; i < octets; i += 1) {
      length = (length << 8) | bytes[cursor++];
    }
  }
  if (length < 0 || cursor + length > bytes.length) {
    throw new Error('ASN.1 DER element extends past buffer end.');
  }
  return {
    tag,
    headerLen: cursor - offset,
    content: bytes.subarray(cursor, cursor + length),
    nextOffset: cursor + length,
  };
}

function bytesEqual(a: Uint8Array, b: Uint8Array): boolean {
  if (a.length !== b.length) return false;
  let diff = 0;
  for (let i = 0; i < a.length; i += 1) {
    diff |= a[i] ^ b[i];
  }
  return diff === 0;
}

function bytesToBase64(bytes: Uint8Array): string {
  let binary = '';
  for (let i = 0; i < bytes.length; i += 1) {
    binary += String.fromCharCode(bytes[i]);
  }
  return btoa(binary);
}

export function isWebCryptoEd25519Available(): boolean {
  return (
    typeof window !== 'undefined' &&
    window.isSecureContext &&
    Boolean(window.crypto?.subtle) &&
    typeof window.crypto.subtle.importKey === 'function' &&
    typeof window.crypto.subtle.sign === 'function'
  );
}

/**
 * Parses an Ed25519 PKCS#8 v1 (RFC 8410) or v2 (`ring::signature::Ed25519KeyPair`)
 * binary DER file, validates OID `1.3.101.112`, extracts the 32-byte private seed,
 * and reconstructs canonical 48-byte PKCS#8 v1 DER accepted by WebCrypto `Ed25519`.
 */
export function extractEd25519SeedAndPubkeyFromPkcs8Der(der: Uint8Array): {
  seed: Uint8Array;
  embeddedPubkey: Uint8Array | null;
} {
  if (der.length < 48 || der.length > 512) {
    throw new Error('Invalid Ed25519 PKCS#8 DER length.');
  }
  const outer = readDerTlv(der, 0);
  if (outer.tag !== 0x30 || outer.nextOffset !== der.length) {
    throw new Error('PKCS#8 key must start with an ASN.1 SEQUENCE.');
  }

  let cursor = outer.headerLen;
  const verTlv = readDerTlv(der, cursor);
  if (verTlv.tag !== 0x02 || verTlv.content.length !== 1 || (verTlv.content[0] !== 0 && verTlv.content[0] !== 1)) {
    throw new Error('PKCS#8 version must be 0 or 1.');
  }
  cursor = verTlv.nextOffset;

  const algTlv = readDerTlv(der, cursor);
  if (algTlv.tag !== 0x30) {
    throw new Error('PKCS#8 missing AlgorithmIdentifier SEQUENCE.');
  }
  const oidTlv = readDerTlv(algTlv.content, 0);
  if (oidTlv.tag !== 0x06 || !bytesEqual(oidTlv.content, OID_ED25519)) {
    throw new Error('Private key OID is not Ed25519 (1.3.101.112).');
  }
  cursor = algTlv.nextOffset;

  const privWrapper = readDerTlv(der, cursor);
  if (privWrapper.tag !== 0x04) {
    throw new Error('PKCS#8 missing privateKey OCTET STRING.');
  }
  const innerPriv = readDerTlv(privWrapper.content, 0);
  if (innerPriv.tag !== 0x04 || innerPriv.content.length !== 32 || innerPriv.nextOffset !== privWrapper.content.length) {
    throw new Error('PKCS#8 privateKey must wrap a 32-byte Ed25519 seed.');
  }
  const seed = new Uint8Array(32);
  seed.set(innerPriv.content);
  cursor = privWrapper.nextOffset;

  let embeddedPubkey: Uint8Array | null = null;
  while (cursor < der.length) {
    const extra = readDerTlv(der, cursor);
    cursor = extra.nextOffset;
    // PKCS#8 v2 publicKey [1] IMPLICIT BIT STRING (0x81) or EXPLICIT wrapper (0xa1)
    if (extra.tag === 0x81 && extra.content.length === 33 && extra.content[0] === 0x00) {
      embeddedPubkey = new Uint8Array(extra.content.subarray(1));
    } else if (extra.tag === 0xa1) {
      const bitStr = readDerTlv(extra.content, 0);
      if (bitStr.tag === 0x03 && bitStr.content.length === 33 && bitStr.content[0] === 0x00) {
        embeddedPubkey = new Uint8Array(bitStr.content.subarray(1));
      }
    }
  }

  return { seed, embeddedPubkey };
}

export async function signUpdatesIndexWithPkcs8File(
  file: File,
  rawIndexJson: string,
  keyId: string,
): Promise<UpdatesIndexSignatureV1> {
  if (!isWebCryptoEd25519Available()) {
    const err = new Error('WebCrypto Ed25519 requires HTTPS or localhost.');
    err.name = 'NotSupportedError';
    throw err;
  }
  const cleanKeyId = keyId.trim();
  if (!cleanKeyId) {
    throw new Error('Signing key_id is required.');
  }
  if (!/^[a-z0-9](?:[a-z0-9._-]{0,62}[a-z0-9])?$/.test(cleanKeyId)) {
    throw new Error('Invalid signing key_id format.');
  }

  const der = new Uint8Array(await file.arrayBuffer());
  const pkcs8V1 = new Uint8Array(PKCS8_V1_PREFIX.length + 32);
  let seed: Uint8Array | null = null;
  let embeddedPubkey: Uint8Array | null = null;
  let payload: Uint8Array | null = null;

  try {
    const extracted = extractEd25519SeedAndPubkeyFromPkcs8Der(der);
    seed = extracted.seed;
    embeddedPubkey = extracted.embeddedPubkey;
    pkcs8V1.set(PKCS8_V1_PREFIX, 0);
    pkcs8V1.set(seed, PKCS8_V1_PREFIX.length);

    const signingKey = await window.crypto.subtle.importKey(
      'pkcs8',
      pkcs8V1,
      { name: 'Ed25519' },
      false,
      ['sign'],
    );

    const encoder = new TextEncoder();
    const domainBytes = encoder.encode(ED25519_SIGNING_DOMAIN);
    const jsonBytes = encoder.encode(rawIndexJson);
    payload = new Uint8Array(domainBytes.length + jsonBytes.length);
    payload.set(domainBytes, 0);
    payload.set(jsonBytes, domainBytes.length);

    const sigBuf = await window.crypto.subtle.sign({ name: 'Ed25519' }, signingKey, payload);
    const sigBytes = new Uint8Array(sigBuf);

    if (embeddedPubkey) {
      const pubBytesCopy = new Uint8Array(embeddedPubkey);
      const verifyKey = await window.crypto.subtle.importKey(
        'raw',
        pubBytesCopy,
        { name: 'Ed25519' },
        false,
        ['verify'],
      );
      const matches = await window.crypto.subtle.verify(
        { name: 'Ed25519' },
        verifyKey,
        sigBytes,
        payload,
      );
      if (!matches) {
        throw new Error('Derived Ed25519 signature did not match PKCS#8 public key.');
      }
    }

    return {
      schema_version: 1,
      key_id: cleanKeyId,
      algorithm: 'ed25519',
      signature_base64: bytesToBase64(sigBytes),
    };
  } finally {
    der.fill(0);
    pkcs8V1.fill(0);
    seed?.fill(0);
    embeddedPubkey?.fill(0);
    payload?.fill(0);
  }
}
