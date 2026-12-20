// A local pipe fixture for the native reader. No provider, network or credentials.
const assert = require('node:assert/strict');
const {createInterface} = require('node:readline');
const input = createInterface({input:process.stdin, crlfDelay:Infinity});
const scenario = process.argv[2];
const operation = 'accounting:GET:/demo';
const threadId = 'ephemeral-fixture';
const tools = Object.fromEntries(['gioi_thieu','tra_cuu','xem_nghiep_vu','code_mode_describe','code_mode_read'].map(name=>
  ['prefix_'+name,{annotations:{readOnlyHint:true,destructiveHint:false}}]));
let seq = 10;
const reply = (id,result) => process.stdout.write(JSON.stringify({id,result})+'\n');
input.on('line', line => {
  const {method,id,params} = JSON.parse(line);
  assert.equal(id,seq++);
  if(id===10){
    assert.equal(method,'thread/start');
    assert.equal(params.sandbox,'read-only');
    assert.equal(params.approvalPolicy,'never');
    assert.equal(params.ephemeral,true);
    return reply(id,{thread:{id:threadId}});
  }
  assert.equal(params.threadId,threadId);
  if(id===11){
    assert.equal(method,'mcpServerStatus/list');
    assert.equal(params.serverName,'demo');
    return reply(id,{data:[{name:'demo',tools}],nextCursor:null});
  }
  assert.equal(method,'mcpServer/tool/call');
  assert.equal(params.server,'demo');
  if(id===12){
    assert.equal(params.tool,'prefix_gioi_thieu');
    const intro={nguoiDung:{ma:scenario==='changed'?'two':'one'},cheDo:'OWNER_FULL',phapNhan:'entity'};
    return reply(id,{content:[{type:'text',text:JSON.stringify(intro)}]});
  }
  assert.notEqual(scenario,'changed','scope mismatch must abort before calling a report');
  if(id===13){
    assert.equal(params.tool,'prefix_code_mode_describe');
    assert.deepEqual(params.arguments,{ids:[operation]});
    return reply(id,{structuredContent:{revision:'v1',operations:[{
      operation:{id:operation,available:true,namespace:'accounting',name:'get_demo',readOnly:true},
      guidance:{method:'GET'},inputSchema:{properties:{legalEntityId:{type:'string'}}}
    }]}});
  }
  assert.equal(id,14);
  assert.equal(params.tool,'prefix_code_mode_read');
  const args=params.arguments;
  assert.deepEqual(args.operations,[operation]);
  assert.equal(args.code,'return await mocsinh.accounting.get_demo(input.data);');
  assert.deepEqual(args.input,{legalEntityId:'entity',bookId:'demo'});
  assert.match(args.executionId,/^[0-9a-f]{8}-[0-9a-f]{4}-7/);
  return reply(id,{structuredContent:{status:'completed',executionId:args.executionId,
    catalogRevision:scenario==='stale'?'v2':'v1',value:{rows:[{total:1000}]}}});
});
