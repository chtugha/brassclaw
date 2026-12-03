import assert from "node:assert/strict";
import test from "node:test";
import { modelTokenLimitsPayload } from "./model-token-limits.js";
const provider={id:"local",revision:7,adapter:"open_ai_completions",description:"Local",default_model:"ornith",context_window_tokens:131072,
  model_token_limits:{other:{max_prefix_tokens:2,max_prompt_tokens:3}}};
test("provider and prefix edits share exact per-model map and revision",()=>{
  const payload=modelTokenLimitsPayload(provider,"ornith","100000","14688",7);
  assert.equal(payload.expected_revision,7);
  assert.deepEqual(payload.model_token_limits,{other:provider.model_token_limits.other,ornith:{max_prefix_tokens:100000,max_prompt_tokens:14688}});
  assert.equal(payload.model_token_limits.ornith.max_prefix_tokens+payload.model_token_limits.ornith.max_prompt_tokens,114688);
  assert.equal(Object.hasOwn(payload,"context_window_tokens"),false);
  assert.equal(Object.hasOwn(payload,"set_active"),false);
  assert.equal(Object.hasOwn(payload,"api_key"),false);
  assert.deepEqual(provider.model_token_limits,{other:{max_prefix_tokens:2,max_prompt_tokens:3}});
});
test("stale unsupported and invalid edits cannot become another settings owner",()=>{
  for (const [prefix,prompt] of [["",1],[1,""],[true,1],[1,null],[-1,1],[1,0],[131072,1],[Number.MAX_SAFE_INTEGER,1],[1.5,1]])
    assert.throws(()=>modelTokenLimitsPayload(provider,"ornith",prefix,prompt,7));
  assert.throws(()=>modelTokenLimitsPayload(provider,"ornith",1,1,6));
  assert.throws(()=>modelTokenLimitsPayload({...provider,model_token_limits:undefined,revision:undefined},"ornith",1,1,7));
  assert.equal(modelTokenLimitsPayload(provider,"ornith",0,1,7).model_token_limits.ornith.max_prefix_tokens,0);
});

test("exact-model context uses the same CAS, stays separate and never borrows another model",()=>{
  const configured={...provider,model_context_windows:{other:8}};
  assert.throws(()=>modelTokenLimitsPayload(configured,"other",4,5,7));
  const payload=modelTokenLimitsPayload(configured,"other",4,5,7,"12");
  assert.deepEqual(payload.model_context_windows,{other:12});
  assert.equal(configured.model_context_windows.other,8);
  assert.deepEqual(modelTokenLimitsPayload(configured,"new",1,2,7,"8").model_context_windows,{other:8,new:8});
  assert.equal(Object.hasOwn(modelTokenLimitsPayload(configured,"other",1,2,7,"").model_context_windows,"other"),false);
  for(const value of ["0","-1","4294967296",true,null,"1.5"])
    assert.throws(()=>modelTokenLimitsPayload(configured,"new",1,1,7,value));
  assert.throws(()=>modelTokenLimitsPayload(configured,"new",1,1,6,"8"));
});

test("model names that coincide with object properties remain exact data",()=>{
  const configured={...provider,model_context_windows:{}};
  for(const name of ["__proto__","constructor","toString"]){
    const payload=modelTokenLimitsPayload(configured,name,1,1,7,"4");
    assert.equal(Object.hasOwn(payload.model_context_windows,name),true);
    assert.equal(payload.model_context_windows[name],4);
    assert.equal(Object.hasOwn(configured.model_context_windows,name),false);
  }
});
