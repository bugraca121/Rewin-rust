-- Run once on a dedicated Supabase project.
begin;
create schema rewin;
revoke all on schema rewin from public, anon, authenticated;
create table rewin.profiles (
 id bigint generated always as identity primary key,
 account uuid unique not null references auth.users on delete cascade,
 name text not null check(name ~ '^[[:alnum:]_.-]{1,22}$')
);
create unique index profile_names on rewin.profiles(lower(name));
create table rewin.posts (
 id bigint generated always as identity primary key,
 author bigint not null references rewin.profiles on delete cascade,
 title text not null check(length(trim(title)) between 1 and 64 and title !~ '[[:cntrl:]]'),
 preview text not null check(length(preview)=57600 and preview ~ '^[a-zA-Z0-9+/]+$'),
 path text unique not null check(path ~ '^[a-f0-9]{64}\.mp4$'),
 ms bigint not null check(ms between 1 and 86400000),
 size bigint not null check(size between 32 and 48000000),
 markers jsonb not null check(jsonb_array_length(markers)<=512),
 created bigint default floor(extract(epoch from now())) not null
);
alter table rewin.posts
 add column youtube_id text check(youtube_id ~ '^[a-zA-Z0-9_-]{11}$'),
 alter column path drop not null,
 alter column size drop not null,
 alter column preview drop not null,
 alter column ms drop not null,
 add constraint rewin_source_check check (
   (youtube_id is null and path is not null and size is not null and preview is not null and ms is not null)
   or (youtube_id is not null and path is null and size is null and preview is null)
 );
create unique index posts_youtube_per_author on rewin.posts(author,youtube_id) where youtube_id is not null;
create index posts_by_author on rewin.posts(author,id);
create table rewin.likes (
 post bigint references rewin.posts on delete cascade, member bigint references rewin.profiles on delete cascade,
 primary key(post,member)
);
create table rewin.follows (
 member bigint references rewin.profiles on delete cascade, other bigint references rewin.profiles on delete cascade,
 primary key(member,other), check(member<>other)
);
create table rewin.comments (
 id bigint generated always as identity primary key,
 post bigint not null references rewin.posts on delete cascade,
 author bigint not null references rewin.profiles on delete cascade,
 body text not null check(length(trim(body)) between 1 and 120 and body !~ '[[:cntrl:]]')
);
create index comments_by_post on rewin.comments(post,id);
revoke all on all tables in schema rewin from public, anon, authenticated;
alter table rewin.profiles enable row level security;
alter table rewin.posts enable row level security;
alter table rewin.likes enable row level security;
alter table rewin.follows enable row level security;
alter table rewin.comments enable row level security;

create table rewin.uploads(
 account uuid primary key references auth.users on delete cascade,
 path text unique not null,
 size bigint not null check(size between 32 and 48000000),
 expires timestamptz not null default now()+interval '15 minutes'
);
alter table rewin.uploads enable row level security;

-- Reserve quota before accepting a file. One pending upload per account.
create function public.rewin_reserve(object_name text,bytes bigint) returns void
language plpgsql security definer set search_path='' as $$
declare uid uuid:=auth.uid();
begin
 if uid is null or auth.jwt()->'app_metadata'->>'rewin_login' is null or object_name !~ '^[a-f0-9]{64}\.mp4$' or bytes not between 32 and 48000000 then
    raise exception 'Geçersiz istek.';
 end if;
 perform pg_advisory_xact_lock(90734219);
 delete from rewin.uploads where account=uid or expires<now();
 if (select count(*) from storage.objects where bucket_id='rewin-clips' and owner_id=uid::text)>=5
 or (select coalesce(sum((metadata->>'size')::bigint),0) from storage.objects where bucket_id='rewin-clips')
 + (select coalesce(sum(size),0) from rewin.uploads)+bytes>850000000 then
    raise exception 'Klip kotası dolu.';
 end if;
 insert into rewin.uploads(account,path,size) values(uid,object_name,bytes);
end $$;
revoke all on function public.rewin_reserve(text,bigint) from public,anon;
grant execute on function public.rewin_reserve(text,bigint) to authenticated;

create function public.rewin_reserved(object_name text) returns boolean
language sql stable security definer set search_path='' as $$
 select exists(select 1 from rewin.uploads where account=auth.uid() and path=object_name and expires>now())
$$;
revoke all on function public.rewin_reserved(text) from public,anon;
grant execute on function public.rewin_reserved(text) to authenticated;

insert into storage.buckets(id,name,public,file_size_limit,allowed_mime_types)
values('rewin-clips','rewin-clips',false,48000000,array['video/mp4']);

create function public.rewin_visible(object_name text) returns boolean
language sql stable security definer set search_path='' as $$
 select exists(select 1 from rewin.posts where path=object_name)
$$;
revoke all on function public.rewin_visible(text) from public,anon;
grant execute on function public.rewin_visible(text) to authenticated;
create policy rewin_new on storage.objects for insert to authenticated
 with check(bucket_id='rewin-clips' and public.rewin_reserved(name));
create policy rewin_watch on storage.objects for select to authenticated
 using(bucket_id='rewin-clips' and (owner_id=(select auth.uid())::text or public.rewin_visible(name)));
create policy rewin_remove on storage.objects for delete to authenticated
 using(bucket_id='rewin-clips' and owner_id=(select auth.uid())::text and not public.rewin_visible(name));

create function rewin.profile(who bigint,me bigint) returns jsonb
language sql stable set search_path='' as $$
 select jsonb_build_object('id',p.id,'name',p.name,
 'posts',(select count(*) from rewin.posts where author=who),
 'followers',(select count(*) from rewin.follows where other=who),
 'following',(select count(*) from rewin.follows where member=who),
 'followed',exists(select 1 from rewin.follows where member=me and other=who))
 from rewin.profiles p where id=who
$$;

create function public.rewin_feed(q jsonb) returns jsonb
language plpgsql security definer set search_path='' as $$
declare
 uid uuid:=auth.uid();
 me bigint;
 op jsonb:=q->'op';
 t jsonb:=q->'tab';
 page_no int:=(q->>'page')::int;
 thread_id bigint:=(t->>'Thread')::bigint;
 profile_id bigint;
 target bigint;
 upload jsonb;
 object_name text;
 file_size bigint;
 events jsonb;
 item jsonb;
 cards jsonb;
 replies jsonb:='[]';
 more boolean;
begin
 if uid is null or auth.jwt()->'app_metadata'->>'rewin_login' is null or page_no is null or page_no not between 0 and 100000 or octet_length(q::text)>130000
 then raise exception 'Geçersiz istek.'; end if;
 select id into me from rewin.profiles where account=uid;
 if me is null then
   insert into rewin.profiles(account,name) values(uid,auth.jwt()->'app_metadata'->>'rewin_login')
   on conflict (account) do nothing;
   select id into strict me from rewin.profiles where account=uid;
 end if;
 profile_id:=coalesce((t->>'User')::bigint,me);
 if op ? 'Rename' then
    raise exception 'Hesap adı değiştirilemez.';
 elsif op ? 'Like' then
    target:=(op->>'Like')::bigint;
    delete from rewin.likes where post=target and member=me;
    if not found then insert into rewin.likes values(target,me); end if;
 elsif op ? 'Follow' then
    target:=(op->>'Follow')::bigint;
    delete from rewin.follows where other=target and member=me;
    if not found then insert into rewin.follows values(me,target); end if;
 elsif op ? 'Comment' then
    insert into rewin.comments(post,author,body) values((op->'Comment'->>0)::bigint,me,op->'Comment'->>1);
 elsif op ? 'RemoveComment' then
    delete from rewin.comments c where c.id=(op->>'RemoveComment')::bigint
      and (c.author=me or exists(select from rewin.posts p where p.id=c.post and p.author=me));
    if not found then raise exception 'Yorum kaldırılamadı.'; end if;
 elsif op ? 'YouTube' then
    upload:=op->'YouTube';
    events:=upload->'markers';
    if upload->>'id' is null or (upload->>'id') !~ '^[a-zA-Z0-9_-]{11}$'
       or (upload->>'ms')::bigint not between 0 and 86400000
       or jsonb_typeof(events) is distinct from 'array' or jsonb_array_length(events)>512 then
        raise exception 'Geçersiz YouTube klibi.';
    end if;
    for item in select value from jsonb_array_elements(events) loop
        if jsonb_typeof(item) is distinct from 'array' or jsonb_array_length(item)<>2
           or jsonb_typeof(item->0)<>'number' or jsonb_typeof(item->1)<>'number'
           or (item->>0)::bigint not between 0 and (upload->>'ms')::bigint-1 or (item->>1)::int not between 1 and 64
        then raise exception 'İşaret geçersiz.'; end if;
    end loop;
    insert into rewin.posts(author,title,youtube_id,ms,markers)
      values(me,upload->>'title',upload->>'id',nullif((upload->>'ms')::bigint,0),events);
 elsif op ? 'Publish' then
    upload:=op->'Publish'; object_name:=q->>'path'; events:=upload->'markers';
    select (metadata->>'size')::bigint into strict file_size from storage.objects
    where bucket_id='rewin-clips' and name=object_name and owner_id=uid::text and metadata->>'mimetype'='video/mp4';
    delete from rewin.uploads where account=uid and path=object_name and size=file_size;
    if not found then raise exception 'Yükleme izni yok.'; end if;
    if file_size is distinct from (upload->>'size')::bigint or jsonb_array_length(events)>512 then
      raise exception 'Klip bilgileri geçersiz.'; end if;
    for item in select value from jsonb_array_elements(events) loop
        if jsonb_array_length(item)<>2 or jsonb_typeof(item->0)<>'number' or jsonb_typeof(item->1)<>'number'
            or (item->>0)::bigint not between 0 and (upload->>'ms')::bigint-1 or (item->>1)::int not between 1 and 64
        then raise exception 'İşaret geçersiz.'; end if;
    end loop;
    insert into rewin.posts(author,title,preview,path,ms,size,markers)
    values(me,upload->>'title',upload->>'preview',object_name,(upload->>'ms')::bigint,file_size,events);
 elsif op ? 'Play' then
    select path,size into strict object_name,file_size from rewin.posts where id=(op->>'Play')::bigint and youtube_id is null;
    return jsonb_build_object('path',object_name,'size',file_size);
 elsif op ? 'Delete' then
    delete from rewin.posts where id=(op->>'Delete')::bigint and author=me returning path into strict object_name;
 elsif op is distinct from '"Read"'::jsonb then raise exception 'İşlem geçersiz.';
 end if;

 select coalesce(jsonb_agg(to_jsonb(card) order by card.id desc),'[]'::jsonb) into cards from (
    select p.id,p.author as "user",u.name,p.title,coalesce(p.preview,'') preview,coalesce(p.ms,0) ms,p.created,p.markers,coalesce(p.size,0) size,p.youtube_id,
        (select count(*) from rewin.likes where post=p.id) likes,
        exists(select from rewin.likes where post=p.id and member=me) liked,
        (select count(*) from rewin.comments where post=p.id) replies
    from rewin.posts p join rewin.profiles u on u.id=p.author
    where (p.youtube_id is null or q->'supports_youtube'='true'::jsonb) and (t='"All"' or (t='"Following"' and exists(select from rewin.follows where member=me and other=p.author))
       or ((t='"Mine"' or t ? 'User') and p.author=profile_id) or p.id=thread_id)
    order by p.id desc limit 5 offset case when thread_id is null then page_no*4 else 0 end
 ) card;
 more:=jsonb_array_length(cards)>4;
 if more then cards:=cards-4; end if;
 if thread_id is not null then
    if jsonb_array_length(cards)=0 then raise exception 'Klip bulunamadı.'; end if;
    select coalesce(jsonb_agg(to_jsonb(reply) order by reply.id desc),'[]'::jsonb) into replies from (
      select c.id,c.author as "user",u.name,c.body as text from rewin.comments c join rewin.profiles u on u.id=c.author
      where c.post=thread_id order by c.id desc limit 6 offset page_no*5
    ) reply;
    more:=jsonb_array_length(replies)>5;
    if more then replies:=replies-5; end if;
 end if;
 return jsonb_build_object('me',rewin.profile(me,me),'profile',rewin.profile(profile_id,me),'posts',cards,
    'comments',replies,'more',more,'video_size',0,'error',null,'removed',case when op ? 'Delete' then object_name end);
end $$;
revoke all on function public.rewin_feed(jsonb) from public, anon;
grant execute on function public.rewin_feed(jsonb) to authenticated;
create table rewin.signup_limits(
 client text primary key,period timestamptz not null,hits int not null
);
alter table rewin.signup_limits enable row level security;
create function public.rewin_signup_allowed(client_id text) returns boolean
language plpgsql security definer set search_path='' as $$
declare n int;
begin
 delete from rewin.signup_limits where period < now()-interval '1 hour';
 insert into rewin.signup_limits as l values(client_id,now(),1)
 on conflict(client) do update set hits=l.hits+1 returning hits into n;
 return n<=12;
end $$;
revoke all on function public.rewin_signup_allowed(text) from public,anon,authenticated;
grant execute on function public.rewin_signup_allowed(text) to service_role;

-- Shared public OAuth identifier. No tokens or client secrets belong here.
create table public.rewin_youtube_config (
  singleton boolean primary key default true check (singleton),
  client_id text not null check (client_id ~ '^[0-9][0-9A-Za-z_-]{5,160}[.]apps[.]googleusercontent[.]com$')
);
alter table public.rewin_youtube_config enable row level security;
revoke all on table public.rewin_youtube_config from public,anon,authenticated;
grant select (client_id) on public.rewin_youtube_config to authenticated;
create policy read_app_client on public.rewin_youtube_config
  for select to authenticated using ((select auth.uid()) is not null);
commit;
