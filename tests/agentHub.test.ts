import test from 'node:test';
import assert from 'node:assert/strict';
import { available, canSend, keyOf, same, short, type Identity, type Session } from '../src/pages/agentHub/hub';

const user: Identity = {kind:'codex',slot:'tk1',email:'test@example.com',logged:true,installed:true};
const s:Session = {
  id:'a', key:'tk1',title:'Review',folder:'D:\\project',access:'agent',network:true,auto:false,
  model:'',effort:'',draft:'Review',output:'',log:[],running:false,step:'',
};
test('duplicate emails do not conflate profile selectors or providers', () => {
  const alias = {...user,slot:'tk2',email:'TEST@example.com'};
  assert.equal(same(user,alias),true);
  assert.notEqual(keyOf(user),keyOf(alias));
  assert.equal(same(user,{...alias,kind:'claude'}),false);
  assert.equal(same({...user,email:undefined},{...alias,email:undefined}),false);
});
test('a message can be sent whenever there is something to send and the account is ready', () => {
  assert.equal(canSend(s,[user]),true);
  for (const changed of [{installed:false},{pending:true},{logged:false},{error:'Failure'}]){
    assert.equal(available({...user,...changed}),false);
    assert.equal(canSend(s,[{...user,...changed}]),false);
  }
  for (const changed of [{key:'tk3'},{draft:'  '},{loading:true},{addingImages:true}])
    assert.equal(canSend({...s,...changed},[user]),false);
  assert.equal(canSend({...s,draft:'',files:['D:/a.png']},[user]),true);
});
test('nothing but the message and the account decides whether a prompt can go', () => {
  // A running session queues the message. No folder means a plain conversation.
  for (const changed of [{running:true},{folder:''},{assigned:'read' as const},{access:'full' as const},{lead:true},
    {job:{id:'1',owner:'2',role:'worker' as const}},{thread:'saved',email:'other@example.com'},{thread:'saved',space:'Team B'}])
    assert.equal(canSend({...s,...changed},[user]),true);
});
test('project names support either path separator and Unicode', () => {
  assert.equal(short('D:\\dự án\\kế toán\\'),'kế toán');
  assert.equal(short('D:/dự án/kế toán'),'kế toán');
});
