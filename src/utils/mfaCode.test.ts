import assert from 'node:assert/strict';
import test from 'node:test';

import { getMfaOtpToken, getMfaTimeRemaining, parseMfaCredentialInput } from './mfaCode.ts';

const secret = 'GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ';

test('accepts Base32 secrets and TOTP links but rejects everything else', () => {
  assert.deepEqual(parseMfaCredentialInput(` ${secret} `), { secret });
  assert.deepEqual(parseMfaCredentialInput('gezd gnbv-gy3t'), { secret: 'gezd gnbv-gy3t' });
  assert.deepEqual(parseMfaCredentialInput(`otpauth://totp/Example:alice?secret=${secret}&issuer=Example`), { secret });
  for (const input of ['', '  ', 'invalid!', `otpauth://hotp/Example:alice?secret=${secret}&counter=1`,
    'otpauth-migration://offline?data=AAAA']) {
    assert.equal(parseMfaCredentialInput(input), null, input);
  }
});

test('generates the RFC 6238 codes and counts down to the next one', () => {
  const now = Date.now;
  Date.now = () => 59_000;
  try {
    assert.equal(getMfaOtpToken(secret), '287082');
    assert.equal(getMfaOtpToken(secret.toLowerCase()), '287082');
    assert.equal(getMfaOtpToken(`otpauth://totp/Example:alice?secret=${secret}&digits=8`), '94287082');
    assert.equal(getMfaOtpToken(`note?secret=${secret}&digits=8`), '94287082');
    assert.equal(getMfaOtpToken('invalid!'), '');
    assert.equal(getMfaOtpToken(''), '');
    assert.equal(getMfaTimeRemaining(), 1);
  } finally {
    Date.now = now;
  }
});
