// A scripted stand-in for the model behind Codex. It speaks just enough of the
// Responses API for the real `codex app-server` to run whole turns, so Agent
// Hub can be exercised end to end without an account.
//
// The last line the "user" sent picks the script:
//   RUN: <cmd>       run a shell command inside the sandbox
//   ESCALATE: <cmd>  ask to run it outside the sandbox (needs approval)
//   TALKRUN: <cmd>   say something, then run the command in the same step
//   SLOW ...         answer slowly, to leave time for a message added mid-turn
//   RECALL           list the user messages the model was given, to show what the conversation still holds
//   anything else    echo the message back
const http = require('http');
const fs = require('fs');

const log = process.argv[3];
const note = (line) => { if (log) fs.appendFileSync(log, line + '\n'); };
const textOf = (item) => (Array.isArray(item.content) ? item.content : []).map((part) => part.text || '').join('\n');

function script(body) {
  const input = body.input || [];
  let lastUser = -1;
  input.forEach((item, index) => { if (item.type === 'message' && item.role === 'user') lastUser = index; });
  const user = lastUser >= 0 ? textOf(input[lastUser]) : '';
  const outputs = input.slice(lastUser + 1).filter((item) => /_output$/.test(item.type || ''));
  const tools = (body.tools || []).map((tool) => tool.name || tool.type);
  if (outputs.length) {
    const last = outputs[outputs.length - 1];
    const out = typeof last.output === 'string' ? last.output : JSON.stringify(last.output);
    return {message: 'Xong. Kết quả công cụ: ' + out.slice(0, 300)};
  }
  const run = /(RUN|ESCALATE|TALKRUN):\s*(.+)/.exec(user);
  if (run) {
    const cmd = run[2].trim();
    const more = run[1] === 'ESCALATE' ? {sandbox_permissions: 'require_escalated', justification: 'Cần ghi ra ngoài thư mục dự án'} : {};
    const say = run[1] === 'TALKRUN' ? 'Tôi sẽ chạy lệnh trước.' : undefined;
    if (tools.includes('exec_command')) return {say, call: {name: 'exec_command', args: {cmd, ...more}}};
    if (tools.includes('shell_command')) return {say, call: {name: 'shell_command', args: {command: cmd, ...more}}};
    if (tools.includes('shell')) return {say, call: {name: 'shell', args: {command: ['bash', '-lc', cmd], ...more}}};
    return {message: 'Không có công cụ chạy lệnh trong: ' + tools.join(', ')};
  }
  if (/RECALL/.test(user)) {
    const seen = input.filter((item) => item.type === 'message' && item.role === 'user').map((item) => textOf(item).trim().split('\n').pop().slice(0, 80));
    return {message: 'Các tin tôi thấy: ' + seen.join(' | ')};
  }
  if (/SLOW/.test(user)) return {message: 'Đây là câu trả lời chậm để thử chèn tin giữa lượt.', pause: 2500};
  return {message: 'Mô hình giả đã nhận: ' + user.split('\n').pop().slice(0, 200)};
}

let count = 0;
const server = http.createServer((req, res) => {
  let raw = '';
  req.on('data', (chunk) => { raw += chunk; });
  req.on('end', async () => {
    note(req.method + ' ' + req.url);
    if (req.method !== 'POST' || !/\/responses(?:\/compact)?$/.test(req.url)) {
      res.writeHead(404, {'content-type': 'application/json'});
      res.end('{"error":{"message":"not found"}}');
      return;
    }
    let body = {};
    try { body = JSON.parse(raw); } catch { /* an empty request gets the echo script */ }
    if (/\/compact$/.test(req.url)) {
      res.writeHead(200, {'content-type': 'application/json'});
      res.end(JSON.stringify({output: [{type: 'message', role: 'assistant', content: [{type: 'output_text', text: 'Tóm tắt của mô hình giả.'}]}]}));
      return;
    }
    const step = script(body);
    note('  ' + JSON.stringify(step).slice(0, 300));
    const id = 'resp_' + (++count);
    res.writeHead(200, {'content-type': 'text/event-stream', 'cache-control': 'no-cache'});
    const send = (type, data) => res.write('event: ' + type + '\ndata: ' + JSON.stringify({type, ...data}) + '\n\n');
    send('response.created', {response: {id}});
    let index = 0;
    const speak = async (text, pause) => {
      const item = 'msg_' + count + '_' + index;
      send('response.output_item.added', {output_index: index, item: {type: 'message', id: item, role: 'assistant', content: []}});
      for (const [n, piece] of (text.match(/[\s\S]{1,12}/g) || []).entries()) {
        if (pause && n === 1) await new Promise((resolve) => setTimeout(resolve, pause));
        send('response.output_text.delta', {item_id: item, output_index: index, content_index: 0, delta: piece});
      }
      send('response.output_item.done', {output_index: index, item: {type: 'message', id: item, role: 'assistant', content: [{type: 'output_text', text}]}});
      index++;
    };
    if (step.say) await speak(step.say);
    if (step.message) await speak(step.message, step.pause);
    if (step.call) {
      const item = {type: 'function_call', id: 'fc_' + count, call_id: 'call_' + count, name: step.call.name, arguments: JSON.stringify(step.call.args)};
      send('response.output_item.added', {output_index: index, item: {...item, arguments: ''}});
      send('response.output_item.done', {output_index: index, item});
    }
    send('response.completed', {response: {id, usage: {input_tokens: 1200, input_tokens_details: {cached_tokens: 800}, output_tokens: 40,
      output_tokens_details: {reasoning_tokens: 0}, total_tokens: 1240}}});
    res.end();
  });
});
server.listen(Number(process.argv[2] || 0), '127.0.0.1', () => console.log('PORT ' + server.address().port));
