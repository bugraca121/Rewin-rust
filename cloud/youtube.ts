// Rewin desktop OAuth exchange. No persistence and no logging of request or response data.
const appId = Deno.env.get("REWIN_YOUTUBE_CLIENT_ID");
const uploadScope = "https://www.googleapis.com/auth/youtube.upload";
function reply(status: number, data: unknown = {error:"unavailable"}) {
  return Response.json(data, {status, headers:{"Cache-Control":"no-store",Pragma:"no-cache"}});
}
function safeString(input: unknown): input is string {
  return typeof input === "string" && input.length > 0 && input.length <= 4096 && !/\s/.test(input);
}
Deno.serve(async (req: Request) => {
  if (req.method !== "POST" || !req.body) return reply(405);
  const auth = req.headers.get("authorization") ?? "";
  if (!/^Bearer \S+$/i.test(auth)) return reply(401);
  if (req.headers.get("content-type")?.split(";")[0] !== "application/json") return reply(415);
  try {
    // Verify with Supabase Auth, including projects using asymmetric signing keys.
    const user = await fetch(Deno.env.get("SUPABASE_URL")! + "/auth/v1/user", {
      headers: {apikey:Deno.env.get("SUPABASE_ANON_KEY")!, Authorization:auth},
      redirect:"error", signal:AbortSignal.timeout(8000)
    });
    if (!user.ok) return reply(401);
    const account = await user.json();
    if (!account.id || account.is_anonymous || account.role !== "authenticated") return reply(403);
    const reader = req.body.getReader();
    const buf = new Uint8Array(8192);
    let size = 0;
    for (;;) {
      const {done,value} = await reader.read();
      if (done) break;
      if (size + value.length > buf.length) return reply(413);
      buf.set(value, size);
      size += value.length;
    }
    let input;
    try { input = JSON.parse(new TextDecoder().decode(buf.subarray(0,size))); }
    catch { return reply(400); }
    if (!appId || input?.client_id !== appId) return reply(400);
    const secret = Deno.env.get("REWIN_YOUTUBE_SECRET");
    if (!secret) return reply(503);
    const form = new URLSearchParams({client_id:appId,client_secret:secret});
    if (input.grant_type === "authorization_code") {
      const {code,code_verifier,redirect_uri} = input;
      if (!safeString(code) || typeof code_verifier !== "string" ||
          !/^[a-f0-9]{64}$/.test(code_verifier) || typeof redirect_uri !== "string" ||
          !/^http:\/\/127\.0\.0\.1:([1-9]\d{0,4})\/$/.test(redirect_uri)) return reply(400);
      const port = Number(redirect_uri.split(":")[2].slice(0,-1));
      if (port < 1024 || port > 65535) return reply(400);
      form.set("code", code);
      form.set("redirect_uri", redirect_uri);
      form.set("code_verifier", code_verifier);
    } else if (input.grant_type === "refresh_token" && safeString(input.refresh_token)) {
      form.set("refresh_token", input.refresh_token);
    } else return reply(400);
    form.set("grant_type", input.grant_type);
    const google = await fetch("https://oauth2.googleapis.com/token", {
      method:"POST",body:form,redirect:"error",signal:AbortSignal.timeout(15000)
    });
    const result = await google.json();
    if (!google.ok) {
      if (result.error === "invalid_grant") return reply(200,{error:"invalid_grant"});
      return reply(google.status === 429 ? 429 : 502);
    }
    if (!safeString(result.access_token) || result.token_type !== "Bearer" ||
        (result.scope && result.scope !== uploadScope)) return reply(502);
    if (input.grant_type === "authorization_code") {
      if (!safeString(result.refresh_token)) return reply(200,{error:"no_refresh"});
      return reply(200,{refresh_token:result.refresh_token});
    }
    return reply(200,{access_token:result.access_token});
  } catch { return reply(502); }
});
