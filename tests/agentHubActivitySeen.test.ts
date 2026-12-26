import {test} from 'node:test';
import assert from 'node:assert/strict';
import {startProgress} from '../src/pages/agentHub/activity';

test('a note the person has already watched being written does not fade in a second time',()=>{
  const feed=startProgress({});
  feed.event('',{type:'commentary',text:'Đọc trước đã.',seen:true});
  feed.event('',{type:'commentary',text:'Ghi chú của phiên con.'});
  assert.deepEqual(feed.snapshot().rows.map(row=>!!row.seen),[true,false]);
});
