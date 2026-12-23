// Run with Node 24. No real accounts or HTTP requests.
import assert from "node:assert/strict";
const id = "123456789-test.apps.googleusercontent.com";
const env = {REWIN_YOUTUBE_CLIENT_ID:id,SUPABASE_URL:"https://rewin.invalid",SUPABASE_ANON_KEY:"anon",REWIN_YOUTUBE_SECRET:"fixture"};
let handler, auth = false, sent = 0, result;
globalThis.Deno = {serve: fn=>handler=fn, env:{get:k=>env[k]}};
globalThis.fetch = async (url,options)=>{
  if(url==="https://rewin.invalid/auth/v1/user"){
    assert.equal(options.headers.Authorization,"Bearer test");
    return Response.json({id:"one",role:"authenticated"},{status:auth?200:401});
  }
  assert.equal(url,"https://oauth2.googleapis.com/token");
  assert.equal(options.redirect,"error");
  const body=options.body;
  assert.equal(body.get("client_secret"),"fixture");
  assert.equal(body.get("client_id"),id);
  assert.equal(body.has("scope"),false);
  sent++;
  return Response.json(result,{status:result.error?400:200});
};
await import("./youtube.ts");
const invoke=async (body, expected, token="Bearer test")=>{
  const r=await handler(new Request("https://rewin.invalid/",{
    method:"POST",headers:{"content-type":"application/json",authorization:token},body:JSON.stringify(body)
  }));
  assert.equal(r.status,expected);
  assert.equal(r.headers.get("cache-control"),"no-store");
  return r.json();
};
const connect={client_id:id,grant_type:"authorization_code",code:"sample",code_verifier:"a".repeat(64),redirect_uri:"http://127.0.0.1:52400/"};
const refresh={client_id:id,grant_type:"refresh_token",refresh_token:"refresh"};
await invoke(connect,401,"");
await invoke(connect,401);
auth=true;
await invoke({...connect,redirect_uri:"https://elsewhere.invalid"},400);
await invoke({...connect,client_id:"other"},400);
await invoke({...connect,code_verifier:"bad"},400);
await invoke({...connect,extra:"x".repeat(8200)},413);
assert.equal(sent,0);
result={token_type:"Bearer",access_token:"access",refresh_token:"refresh",scope:"https://www.googleapis.com/auth/youtube.upload"};
assert.deepEqual(await invoke({...connect,scope:"other",client_secret:"ignore"},200),{refresh_token:"refresh"});
assert.deepEqual(await invoke(refresh,200),{access_token:"access"});
result={error:"invalid_grant",error_description:"private"};
assert.deepEqual(await invoke(refresh,200),{error:"invalid_grant"});
result={error:"invalid_client",error_description:"private"};
assert.deepEqual(await invoke(refresh,502),{error:"unavailable"});
assert.equal(sent,4);
delete env.REWIN_YOUTUBE_SECRET;
await invoke(connect,503);
console.log("OAuth exchange tests passed");
