import assert from 'node:assert/strict';
import test from 'node:test';
import {
  consumeQueuedExternalProviderImportForPlatform,
  queueExternalProviderImport,
} from '../utils/externalProviderImport';

test('Qoder CN external import payload is not consumed by the global Qoder page', () => {
  queueExternalProviderImport({
    providerId: 'qoder_cn',
    page: 'qoder-cn',
    token: 'cn-fixture-token',
    autoImport: true,
    activate: false,
  });

  // 队列是单槽且平台不匹配时保留 payload：若 CN 页面按 'qoder' 消费就会串区，
  // 随后切到国际版页面时 CN 的 token 会被填进国际版表单。
  assert.equal(consumeQueuedExternalProviderImportForPlatform('qoder'), null);

  const consumed = consumeQueuedExternalProviderImportForPlatform('qoder_cn');
  assert.equal(consumed?.token, 'cn-fixture-token');
  assert.equal(consumeQueuedExternalProviderImportForPlatform('qoder_cn'), null);
});

test('global Qoder import payload is not consumed by the Qoder CN page', () => {
  queueExternalProviderImport({
    providerId: 'qoder',
    page: 'qoder',
    token: 'global-fixture-token',
    autoImport: true,
    activate: false,
  });

  assert.equal(consumeQueuedExternalProviderImportForPlatform('qoder_cn'), null);
  assert.equal(
    consumeQueuedExternalProviderImportForPlatform('qoder')?.token,
    'global-fixture-token',
  );
});
