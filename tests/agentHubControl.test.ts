import assert from 'node:assert/strict';
import test from 'node:test';
import {approvalTarget,alarmMismatch,blockedAction,controls,matchingSessions,nextDue,periods,pooled,restoreAlarm,sharedContext,transientRead,workerLimit} from '../src/pages/agentHub/control';
import {formsFor,initialFields,overview,reports,values} from '../src/pages/agentHub/businessData';
import {signature} from '../src/pages/agentHub/director';
import {chooseModel} from '../src/pages/agentHub/supervisor';
import type {Identity,Session} from '../src/pages/agentHub/hub';
import type {Reminder} from '../src/pages/agentHub/operations';

const owner:Identity={slot:'tk1',kind:'codex',email:'demo@example.test',space:'test',logged:true,installed:true};
const row={id:'one',title:'Đối soát',folder:'A',key:'tk1',mode:'read',effort:'',model:'',log:[{type:'reply',text:'Bằng chứng'}]} as Session;
const alarm:Reminder={id:'x',identity:signature(owner),session:'one',folder:'A',due:1000,interval:periods[0],text:'read',active:true,model:'',effort:'',visible:false,resume:true};

test('periodic alarms skip missed occurrences and never replay an interrupted claim',()=>{
  assert.equal(nextDue(1000,3600000,999),1000);
  assert.equal(nextDue(1000,3600000,1000),3601000);
  assert.equal(restoreAlarm(alarm,7201500).due,10801000);
  for(const change of [{claimed:true},{resume:undefined},{active:false},{interval:0},{interval:-1},{text:''},{folder:''}])
    assert.equal(restoreAlarm({...alarm,...change},10000).active,false);
});
test('a week of hourly restarts preserves cadence, skips downtime and never revives a claim',()=>{
  let current=alarm;
  for(let hour=0;hour<168;hour++){
    const now=alarm.due+hour*alarm.interval+1711;
    current=restoreAlarm(current,now);
    assert.equal(current.due,alarm.due+(hour+1)*alarm.interval);
    assert.equal(current.active,true);
    assert.deepEqual(restoreAlarm(current,now),current);
  }
  const paused=restoreAlarm({...current,claimed:true},current.due);
  assert.equal(restoreAlarm(paused,current.due+10*alarm.interval).active,false);
});
test('schedule is bound to identity, working directory, model and read access',()=>{
  assert.equal(alarmMismatch(alarm,row,owner),'');
  for(const change of [{folder:'B'},{server:'orders'},{effort:'high'},{auto:true},{network:true},{full:true},{paused:1},{mode:'write' as const}])
    assert.ok(alarmMismatch(alarm,{...row,...change},owner));
  for(const change of [{space:'other'},{email:'other@example.test'},{logged:false},{pending:true}])
    assert.ok(alarmMismatch(alarm,row,{...owner,...change}));
});
test('startup uses bounded concurrent probes and handles empty inventories',async()=>{
  const items=[1,2,3,4,5,6],seen:number[]=[];let live=0,peak=0;
  await pooled(items,2,async n=>{
    peak=Math.max(peak,++live);seen.push(n);await Promise.resolve();live--;
  });
  assert.equal(peak,2);assert.deepEqual(seen,items);
  await pooled([],1,async()=>{assert.fail()});
});
test('resource caps and routing never turn down scrutiny of a write or review',()=>{
  const a={...owner,models:[{id:'gpt-main',base:true,label:'standard',efforts:['high','medium']},{id:'gpt-test-mini',label:'mini',efforts:['low']}]};
  assert.equal(workerLimit(4,controls({strategy:'economy'})),2);
  assert.equal(workerLimit(1,controls({workers:4})),1);
  assert.equal(workerLimit(4,controls({workers:1})),1);
  assert.equal(chooseModel(a,'read','Tóm tắt tệp',0,'economy').model,'gpt-test-mini');
  assert.equal(chooseModel(a,'read','Liệt kê tệp',0,'thorough').effort,'high');
  for(const role of ['review','write'] as const)assert.equal(chooseModel(a,role,'Liệt kê tệp',0,'economy').effort,'high');
});
test('central restrictions cover direct, team, configuration and project operations',()=>{
  const caps=controls({freezeEdits:true,blockConnections:true,blockFull:true});
  for(const input of [{action:'run',mode:'write'},{action:'run',mode:'read',kind:'agy'},{action:'run',full:true},
    {action:'worktree'},{action:'integrateWork'},{action:'connections',op:'install'}])assert.ok(blockedAction(input,caps));
  for(const input of [{action:'stop'},{action:'run',mode:'read'},{action:'connections',op:'probe'}])assert.equal(blockedAction(input,caps),'');
  assert.ok(transientRead('Chưa gửi tin · Codex chưa trả lời thread/start.'));
  assert.equal(transientRead('Codex chưa trả lời turn/start.'),false);
  assert.equal(transientRead('ECONNRESET'),false);
  assert.equal(blockedAction({action:'connections',op:'business'},caps),'');
  for(const e of ['429','Đã dừng','quota','MCP network error','auth timeout','permission denied','bad request'])assert.equal(transientRead(e),false);
});
test('approval opens the exact CEO job, with fallback to the original worker',()=>{
  const lead={...row,job:{id:'job',owner:'one',role:'lead' as const}};
  const worker={...row,id:'two',job:{id:'job',owner:'one',role:'write' as const}};
  assert.equal(approvalTarget([lead,worker],worker),'one');
  assert.equal(approvalTarget([{...lead,job:{...lead.job,id:'other'}},worker],worker),'two');
});
test('notes travel only to explicit project folders and search handles Vietnamese without accents',()=>{
  const notes=[{id:'1',title:'Lịch',text:'Nội dung',folders:['A','B'],updated:100}];
  assert.match(sharedContext(notes,'B',''),/Nội dung/);
  for(const folder of ['A/child','C',''])assert.equal(sharedContext(notes,folder,''),'');
  assert.equal(sharedContext(notes,'A','Nội dung'),'');
  assert.deepEqual(matchingSessions([row],'doi bang'),[row]);
  assert.deepEqual(matchingSessions([row],'other'),[]);
});
test('accounting discovery filters unavailable and mutating routes and binds a catalog revision',()=>{
  const row={kind:'accounting',namespace:'accounting',id:'accounting:GET:/summary',title:'Tổng hợp',readOnly:true,available:true};
  const page={offset:40,nextOffset:80,operations:[row,{...row,available:false},{...row,readOnly:false},
    {...row,id:'accounting:POST:/other'},{...row,namespace:'other'}]};
  assert.deepEqual(reports(page),{items:[{loai:row.id,moTa:row.title}],next:80});
  assert.equal(reports({...page,nextOffset:40}).next,undefined);
  assert.throws(()=>reports({...page,accounting:{unavailable:'DISABLED'}}));
  const data={loai:row.id,schemaThamSo:{properties:{}}};
  assert.throws(()=>formsFor(data,row.id));
  assert.equal(formsFor({...data,revision:'r1'},row.id)[0].revision,'r1');
});
test('report alternatives retain legal entity, typed choices and required constants independently',()=>{
  const report={loai:'accounting:GET:/choices',revision:'r2',schemaThamSo:{allOf:[
    {properties:{legalEntityId:{type:'string'}},required:['legalEntityId']},
    {oneOf:[{properties:{purpose:{const:'LIST'},limit:{enum:[0,1,2]}},required:['purpose']},
      {properties:{purpose:{const:'DETAIL'},detail:{type:'string'}},required:['detail']}]}
  ]}};
  const [first,second]=formsFor(report,report.loai);
  const fields=initialFields(first,'demo');
  assert.deepEqual({...fields},{purpose:'LIST',legalEntityId:'demo'});
  assert.deepEqual({...values(first,{...fields,purpose:'DETAIL',detail:'ignored',limit:'0'})},
    {legalEntityId:'demo',purpose:'LIST',limit:0});
  assert.throws(()=>values(first,{...fields,limit:'3'}));
  assert.throws(()=>values(second,fields));
  assert.throws(()=>formsFor({...report,schemaThamSo:{anyOf:Array(25).fill({properties:{}})}},report.loai));
  assert.throws(()=>initialFields({properties:{legalEntityId:{const:'another'}}},'demo'));
});
test('business lookup parameters come from the matching schema and preserve zero values',()=>{
  const valid={nguoiDung:{ten:'Demo',ma:'one'},phapNhan:'demo',cheDo:'STANDARD',traCuu:[{loai:'ton',moTa:'Tồn'}]};
  assert.equal(overview(valid).traCuu.length,1);
  assert.throws(()=>overview({...valid,nguoiDung:{ten:'Demo'}}));
  assert.throws(()=>overview({...valid,traCuu:[null]}));
  const response={loai:'ton',schemaThamSo:{required:['id'],properties:{id:{type:'string'},limit:{type:'integer'},show:{type:'boolean'},list:{type:'array'}}}};
  const form=formsFor(response,'ton')[0];
  assert.throws(()=>formsFor(response,'other'));
  assert.throws(()=>values(form,{}));
  assert.throws(()=>values(form,{id:'1',limit:'3.4'}));
  assert.deepEqual({...values(form,{id:'001',limit:'0',show:'false',extra:'ignored',list:'a,b'})},{id:'001',limit:0,show:false,list:['a','b']});
});
