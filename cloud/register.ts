// Only username accounts are issued here. No user-controlled email or admin parameters.
const url = Deno.env.get("SUPABASE_URL")!;
const key = Deno.env.get("SUPABASE_SERVICE_ROLE_KEY")!;
const headers = {apikey: key, Authorization: "Bearer " + key, "Content-Type":"application/json"};
const reply = (status: number) => Response.json({ok: status===201}, {status});
Deno.serve(async (req) => {
  if (req.method !== "POST" || !req.body) return reply(405);
  const reader = req.body.getReader();
  const data = new Uint8Array(1024);
  let n = 0;
  for (;;) {
    const {done, value} = await reader.read();
    if (done) break;
    if (n + value.length > data.length) return reply(413);
    data.set(value,n);
    n+=value.length;
  }
  try {
    const {login, password} = JSON.parse(new TextDecoder().decode(data.subarray(0,n)));
    if (typeof login !== "string" || !/^[a-z0-9_]{3,22}$/.test(login) ||
        typeof password !== "string" || password.length < 10 || new TextEncoder().encode(password).length>72)
      return reply(400);
    const ip = req.headers.get("x-forwarded-for")?.split(",").at(-1)?.trim() || "unknown";
    const hash = await crypto.subtle.digest("SHA-256",new TextEncoder().encode(ip));
    const quota = await fetch(url+"/rest/v1/rpc/rewin_signup_allowed",{
      method:"POST", headers, body:JSON.stringify({client_id:Array.from(new Uint8Array(hash)).join("-")})
    });
    if (!quota.ok || await quota.json() !== true) return reply(429);
    const res = await fetch(url+"/auth/v1/admin/users",{
      method:"POST", headers, body:JSON.stringify({
        email:login+"@accounts.rewin.invalid",password,email_confirm:true,app_metadata:{rewin_login:login}
      })
    });
    await res.body?.cancel();
    if (res.ok) return reply(201);
    return reply([409,422].includes(res.status) ? 409 : 502);
  } catch { return reply(400); }
});