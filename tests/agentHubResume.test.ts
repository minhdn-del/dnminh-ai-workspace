import test from 'node:test';
import assert from 'node:assert/strict';
import {lastStop, resumeMessage} from '../src/pages/agentHub/resume';

const tag = '<!-- dn-resume {"name":"Lấy giá Zalo","summary":"Công tắc hồ sơ đã xong, chưa bấm thử"} -->';

test('the note of a project says what it is, where the work stopped and what comes next', () => {
  const stop = lastStop([tag, '', '# CHECKPOINT — Lấy giá Zalo', '', '## Mã nằm ở đâu', '- Trên máy', '', '## Tình trạng', '- Đã xong **công tắc**.', '',
    '## 0. LÀM TIẾP Ở ĐÂY: bản 3.2', '', '- Việc kế tiếp là `LẤY FILE` thật.', '1. Rồi gửi [bản thử](https://example.test/a).', '- c', '- d', '', '## Còn lại', '- e'].join('\r\n'));
  assert.deepEqual([stop.name, stop.summary], ['Lấy giá Zalo', 'Công tắc hồ sơ đã xong, chưa bấm thử']);
  // The part that says "continue here" wins over the state of things, wherever it stands.
  assert.equal(stop.where, 'LÀM TIẾP Ở ĐÂY: bản 3.2');
  assert.deepEqual(stop.lines, ['Việc kế tiếp là LẤY FILE thật.', 'Rồi gửi bản thử.', 'c']);
});

test('a note written another way is still read, and a damaged tag costs only the tag', () => {
  assert.deepEqual(lastStop('<!-- dn-resume {hỏng} -->\n# Dự án\n\n## Tình trạng\n- Đang chạy tốt'), {where: 'Tình trạng', lines: ['Đang chạy tốt']});
  assert.deepEqual(lastStop('# MSTrans — kiểm tra\n\n## 27/12 — Chi phí dịch\nĐã tra giá.\n\n## 26/12 — Bản cũ\nCũ'), {where: '27/12 — Chi phí dịch', lines: ['Đã tra giá.']});
  assert.deepEqual(lastStop('Chỉ có một dòng'), {lines: ['Chỉ có một dòng']});
  assert.deepEqual(lastStop('﻿  \n'), {lines: []});
});

test('keys and passwords written in a note are not shown, and long lines are cut', () => {
  const {lines} = lastStop('## Còn dở\n- password: abc123XYZ\n- ' + 'dài '.repeat(200));
  assert.doesNotMatch(lines.join(), /abc123XYZ/);
  assert.ok(lines[1].length <= 200 && lines[1].endsWith('…'));
});

test('continuing asks the AI to read the note itself and to say where things stand before it changes anything', () => {
  const text = resumeMessage('D:\\app\\CHECKPOINT.md');
  assert.ok(text.includes('D:\\app\\CHECKPOINT.md') && text.includes('Trước khi sửa'));
});
