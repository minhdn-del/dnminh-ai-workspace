import test from 'node:test';
import assert from 'node:assert/strict';
import { available, canSend, keyOf, same, short, type Identity, type Session } from '../src/pages/agentHub/hub';

const user: Identity = {kind:'codex',slot:'tk1',email:'test@example.com',logged:true,installed:true};
const s:Session = {
  id:'a', key:'tk1',title:'Review',folder:'D:\\project',mode:'read',network:false,auto:false,
  model:'',effort:'',draft:'Review',output:'',log:[],running:false,step:'',
};
test('duplicate emails do not conflate profile selectors or providers', () => {
  const alias = {...user,slot:'tk2',email:'TEST@example.com'};
  assert.equal(same(user,alias),true);
  assert.notEqual(keyOf(user),keyOf(alias));
  assert.equal(same(user,{...alias,kind:'claude'}),false);
  assert.equal(same({...user,email:undefined},{...alias,email:undefined}),false);
});
test('profile and session must both be ready before dispatch', () => {
  assert.equal(canSend(s,[user]),true);
  for (const changed of [{installed:false},{pending:true},{logged:false},{error:'Failure'}]){
    assert.equal(available({...user,...changed}),false);
    assert.equal(canSend(s,[{...user,...changed}]),false);
  }
  for (const changed of [{running:true},{folder:''},{key:'tk3'},{draft:'  '}]){
    assert.equal(canSend({...s,...changed},[user]),false);
  }
});
test('resuming a Codex conversation cannot silently switch email', () => {
  assert.equal(canSend({...s,thread:'saved',email:'other@example.com'},[user]),false);
  assert.equal(canSend({...s,thread:'saved',email:user.email},[user]),true);
});
test('parallel sends cannot resume a thread in another workspace on the same email', () => {
  const previous = {...s, thread:'saved', email:user.email, space:'Team A'};
  assert.equal(canSend(previous,[{...user, space:'Team A'}]),true);
  assert.equal(canSend(previous,[{...user, space:'Team B'}]),false);
  assert.equal(canSend(previous,[user]),false);
  assert.equal(canSend({...previous, space:undefined},[{...user, space:'Team B'}]),false);
  assert.equal(canSend({...previous, space:undefined},[user]),true);
  assert.equal(canSend({...previous, email:undefined},[user]),false);
});
test('project names support either path separator and Unicode', () => {
  assert.equal(short('D:\\dự án\\kế toán\\'),'kế toán');
  assert.equal(short('D:/dự án/kế toán'),'kế toán');
});
