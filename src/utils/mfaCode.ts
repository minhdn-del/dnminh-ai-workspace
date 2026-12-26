import * as OTPAuth from 'otpauth';

/** Codes for the 2FA secret kept in an account note. Nothing is stored here. */

function normalizeBase32(raw: string): string | null {
  const cleaned = raw.trim().replace(/[\s-]/g, '').toUpperCase();
  return /^[A-Z2-7]+=*$/.test(cleaned) ? cleaned : null;
}

function readUriParameter(uri: string, name: string): string {
  const value = uri.match(new RegExp(`(?:^|[?&])${name}=([^&\\s]+)`, 'i'))?.[1] ?? '';
  try {
    return decodeURIComponent(value).trim();
  } catch {
    return value.trim();
  }
}

function parseTotpUri(input: string): OTPAuth.TOTP | null {
  try {
    const parsed = OTPAuth.URI.parse(input);
    return parsed instanceof OTPAuth.TOTP ? parsed : null;
  } catch {
    return null;
  }
}

/** Accepts a Base32 secret or an otpauth://totp link and returns the secret to keep. */
export function parseMfaCredentialInput(rawInput: string): { secret: string } | null {
  const input = rawInput.trim();
  if (!input) return null;
  const totp = parseTotpUri(input);
  const secret = totp ? readUriParameter(input, 'secret') || totp.secret.base32 : input;
  return normalizeBase32(secret) ? { secret } : null;
}

function buildTotp(rawSecret: string): OTPAuth.TOTP | null {
  const raw = rawSecret.trim();
  if (!raw) return null;
  const parsed = parseTotpUri(raw);
  if (parsed) return parsed;

  // Imported notes may hold a link the strict parser rejects.
  const linked = normalizeBase32(readUriParameter(raw, 'secret'));
  const secret = linked ?? normalizeBase32(raw);
  if (!secret) return null;
  const positive = (name: string, fallback: number) => {
    const value = linked ? Number(readUriParameter(raw, name)) : 0;
    return Number.isFinite(value) && value > 0 ? value : fallback;
  };
  const algorithm = linked ? readUriParameter(raw, 'algorithm').toUpperCase() : '';
  try {
    return new OTPAuth.TOTP({
      secret: OTPAuth.Secret.fromBase32(secret),
      period: positive('period', 30),
      digits: positive('digits', 6),
      algorithm: ['SHA1', 'SHA256', 'SHA512'].includes(algorithm) ? algorithm : undefined,
    });
  } catch {
    return null;
  }
}

export function getMfaOtpToken(secret: string): string {
  try {
    return buildTotp(secret)?.generate() ?? '';
  } catch {
    return '';
  }
}

export function getMfaTimeRemaining(): number {
  return 30 - (Math.floor(Date.now() / 1000) % 30);
}
